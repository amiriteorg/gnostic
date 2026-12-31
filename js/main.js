import { GPU, V, M, clamp, smooth, slices, turn } from './gl.js';
import { Post } from './post.js';
import { Bodies } from './bodies.js';
import { Camera } from './camera.js';
import { SCENES } from './scenes/index.js';
import { lesson, onward, welcome, hint, learned, name } from './guide.js';

const $ = id => document.getElementById(id), canvas = $('view'), root = document.documentElement;
const reduced = matchMedia('(prefers-reduced-motion:reduce)').matches;
const S = { scene: null, plate: 0, p: {}, tween: null, t: 0, paused: reduced, fade: 0, trip: null, wide: NaN, worked: 0, quality: .67, auto: true, level: {}, ready: new Set(), front: false };
let g, post, bodies; const cam = new Camera();

// ---- lengths -----------------------------------------------------------------------------------------------
const trim = x => +x.toPrecision(3) >= 1000 ? Math.round(+x.toPrecision(3)).toLocaleString('en-US') : String(+x.toPrecision(3));
export function len(m) {
  const U = [[1e-12, 'pm'], [1e-9, 'nm'], [1e-6, 'µm'], [1e-3, 'mm'], [1e-2, 'cm'], [1, 'm'], [1e3, 'km']];
  if (m >= 1e9) return trim(m / 1e9) + ' million km'; let u = U[0]; for (const k of U) if (m >= k[0] * .9999) u = k; return trim(m / u[0]) + ' ' + u[1];
}

// ---- page --------------------------------------------------------------------------------------------------
const L0 = -11, L1 = 12;
function ruler() {
  const w = innerWidth, nav = $('ruler'), pad = 28, X = l => pad + (l - L0) / (L1 - L0) * (w - 2 * pad), n = SCENES.length, cw = (w - 2 * pad) / n, y = 72;
  if (!nav.firstChild) {
    nav.innerHTML = '<svg aria-hidden="true"></svg><div class="names"></div>';
    SCENES.forEach(s => { const b = document.createElement('button'); b.textContent = s.name; b.onclick = () => go(s.id); b.id = 'go-' + s.id; nav.lastChild.append(b); });
  }
  let h = `<path d="M${pad} ${y}H${w - pad}" stroke="currentColor" opacity=".5"/>`;
  for (let l = L0; l <= L1; l++) h += `<path d="M${X(l)} ${y}v${l % 3 ? 5 : 9}" stroke="currentColor" opacity=".5"/>` + (l % 3 ? '' : `<text x="${X(l) + (l === L1 ? 14 : 0)}" y="${y + 23}" text-anchor="${l === L1 ? 'end' : 'middle'}" fill="currentColor" opacity=".72">${{ '-9': '1 nm', '-6': '1 µm', '-3': '1 mm', 0: '1 m', 3: '1 km', 6: '1,000 km', 9: '1 million km', 12: '1 billion km' }[l]}</text>`);
  SCENES.forEach((s, i) => { if (s.mag == null) return; const x0 = pad + cw * (i + .5), x1 = X(s.mag), on = s === S.scene; h += `<path d="M${x0} 42C${x0} ${y - 8} ${x1} 46 ${x1} ${y}" fill="none" stroke="currentColor" stroke-width="${on ? 1.6 : 1}" opacity="${on ? .95 : .32}"/><path d="M${x1} ${y - 4}l4 4l-4 4l-4 -4z" fill="${on ? 'var(--amber)' : 'currentColor'}"/>`; });
  h += `<path id="needle" d="M0 ${y - 11}V${y + 8}" stroke="var(--amber)" stroke-width="3"/>`;
  nav.firstChild.innerHTML = h; nav.X = X;
}
function panel() {
  const s = S.scene, pl = s.plates[S.plate];
  root.classList.toggle('front', S.front); $('field').textContent = s.field; $('title').textContent = s.title;
  const st = $('steps'); if (st.scene !== s) { st.scene = s; st.replaceChildren(...s.plates.map((q, i) => { const b = document.createElement('button'); b.textContent = q.title; b.onclick = () => go(s.id, i); return b; })); }
  [...st.children].forEach((b, i) => { b.setAttribute('aria-current', i === S.plate); if (i === S.plate && innerWidth <= 1000) st.scrollTo({ left: b.offsetLeft - 40, behavior: 'smooth' }); });
  if (S.front) welcome(SCENES, s, go); else lesson(s, S.plate, api); onward(SCENES, s, S.plate, go); $('real').lastElementChild.innerHTML = s.real; $('real').open = false; $('said').textContent = S.front ? '' : `${s.title}. ${pl.title}.`;
  const C = $('controls'); C.replaceChildren(); C.onsubmit = e => e.preventDefault();
  for (const c of (s.controls || [])) {
    if (pl.controls && !pl.controls.includes(c.id)) continue;
    if (c.options) {
      const f = document.createElement('fieldset'); f.className = 'choice'; f.innerHTML = `<legend>${c.label}</legend><div></div>`;
      c.options.forEach(([v, n]) => { const b = document.createElement('button'); b.type = 'button'; b.textContent = n; b.dataset.v = v; b.onclick = () => { S.tween = null; S.p[c.id] = v; s.change?.(c.id, S.p, api); sync(); }; f.lastChild.append(b); }); f.sync = () => [...f.lastChild.children].forEach(b => b.setAttribute('aria-pressed', String(S.p[c.id]) === b.dataset.v)); C.append(f);
    } else {
      const l = document.createElement('label'); l.innerHTML = `<span>${c.label}</span><output></output><input type="range" id="c-${c.id}" min="${c.min}" max="${c.max}" step="${c.step || (c.max - c.min) / 500}">`;
      const i = l.lastChild; i.oninput = () => { if (S.tween) delete S.tween.b[c.id]; S.p[c.id] = +i.value; s.change?.(c.id, S.p, api); sync(); }; l.sync = () => { if (document.activeElement !== i || S.tween) i.value = S.p[c.id]; l.children[1].textContent = c.fmt ? c.fmt(S.p[c.id]) : S.p[c.id]; }; C.append(l);
    }
  }
  const lb = $('labels'); lb.pin = false; lb.replaceChildren(...(pl.labels || []).map(q => { const d = document.createElement('div'), sp = document.createElement('span'); sp.textContent = q.text; d.append(sp); const a = (q.a ?? -30) * Math.PI / 180, l = (q.l ?? 44) * (innerWidth > 1000 ? 1 : .6); d.lx = Math.cos(a) * l; d.ly = Math.sin(a) * l; d.style.cssText = `--a:${a}rad;--l:${l}px;--x:${Math.cos(a) * l}px;--y:${Math.sin(a) * l}px;opacity:0`; if (Math.cos(a) < 0) d.className = 'l'; d.q = q; return d; }));
  $('facts').key = ''; sync(); ruler();
  document.querySelectorAll('#ruler .names button').forEach(b => { const on = b.id === 'go-' + s.id; b.setAttribute('aria-current', on); if (on && innerWidth <= 1000) b.parentNode.scrollTo({ left: b.offsetLeft - innerWidth / 2 + b.offsetWidth / 2, behavior: 'smooth' }); });
}
const sync = () => [...$('controls').children].forEach(c => c.sync());

// ---- moving between scenes and parts -----------------------------------------------------------------------
const base = (s, plate) => Object.assign({}, s.p, ...s.plates.slice(0, plate + 1).map(x => x.p)); // where every control stands when a part opens
export async function go(id, plate = 0, jump = false, front = false) {
  const s = SCENES.find(x => x.id === id) || SCENES[S.home]; plate = clamp(plate, 0, s.plates.length - 1); const pl = s.plates[plate], fresh = s !== S.scene, q = base(s, plate); S.front = front; S.held = null;
  const h = front ? '' : '#' + s.id + (plate ? '-' + (plate + 1) : ''); if (location.hash !== h) history.replaceState(null, '', h || location.pathname + location.search);
  S.plate = plate;
  if (fresh) { S.trip = depart(s); S.scene?.leave?.(); S.scene = s; S.fade = 0; S.t = 0; S.p = { ...q }; S.tween = null; post && (post.reset = true); bodies && (bodies.haveShadow = false); $('load').classList.remove('done'); }
  else { S.tween = jump ? null : { a: { ...S.p }, b: q, s: 0 }; if (jump) S.p = { ...q }; for (const k in q) if (typeof q[k] !== 'number') S.p[k] = q[k]; }
  cam.min = s.min ?? .01; cam.max = s.max ?? 1e5; panel(); s.change?.('*', { ...q }, api); (s.camera || cam).set(pl.cam || {}, fresh || jump); $('scroll').scrollTop = $('panel').scrollTop = 0; hint(front ? null : s);
  if (!S.ready.has(s)) {
    const bar = $('bar').firstChild; bar.style.width = '2%'; $('loadtext').textContent = s.loading || 'Preparing';
    try { await prepare(s, f => { bar.style.width = clamp(f) * 100 + '%'; }); S.ready.add(s); if (S.scene === s) { (s.camera || cam).set(s.plates[S.plate].cam || {}, true); sync(); } }
    catch (e) { console.error(e); if (S.scene === s) { $('loadtext').textContent = 'This scene could not start: ' + e.message.slice(0, 200); uncover(true); } return; }
  }
  if (S.scene === s) { $('load').classList.add('done'); uncover(); }
}
// The engraving stands before everything until the first scene is there. Then what says how far loading is moves on to the scenes.
function uncover(now) {
  const c = $('cover'); if (!c || c.classList.contains('gone')) return; const off = () => { $('stage').append($('load')); c.remove(); };
  if (now) return off(); const e = $('eye'), wait = S.front && e.complete && e.naturalWidth ? Math.max(0, 1900 - performance.now()) : 0; // long enough to be seen
  setTimeout(() => { c.classList.add('gone'); setTimeout(off, 1100); }, wait);
}
// Everything a scene needs before its first picture, a little at a time: larger slices for the scene being waited for than for one that comes later
const starting = new Map();
function prepare(s, tell) {
  const job = starting.get(s) || {}; if (tell) job.tell = tell; if (job.done) return job.done; starting.set(s, job);
  const rest = slices(() => S.scene === s ? 11 : 3), worked = async () => { S.worked = performance.now(); await rest(); }; worked.most = rest.most;
  return job.done = s.init(api, f => { if (S.scene === s) job.tell?.(f); }, worked).then(() => g.linked()).catch(e => { starting.delete(s); throw e; });
}
// While a scene is being looked at, the ones near it are made ready, so that going there never means waiting
let ahead = false;
setInterval(async () => {
  const n = SCENES.length, k = SCENES.indexOf(S.scene), s = ahead || document.hidden || navigator.connection?.saveData || !S.ready.has(S.scene) || S.fade < 1 ? null : [S.front ? SCENES[0] : null, SCENES[(k + 1) % n], SCENES[(k + n - 1) % n], SCENES[(k + 2) % n]].find(x => x && !S.ready.has(x) && !x.failed); if (!s) return;
  ahead = true; try { await prepare(s); await turn(); if (await rehearse(s)) S.ready.add(s); } catch (e) { s.failed = true; console.warn(s.id, e.message); } ahead = false;
}, 600);
// Pictures that nobody sees, so that the graphics driver has built everything the scene draws with
const rehearse = s => g.first(() => hidden(s), () => S.scene !== s && S.fade >= 1);
function hidden(s) {
  const was = { scene: S.scene, plate: S.plate, p: S.p, f: S.f }, C = s.camera || new Camera();
  try { S.scene = s; S.plate = 0; S.p = base(s, 0); s.change?.('*', { ...S.p }, api); C.set(s.plates[0].cam || {}, true); C.step(0); const f = C.frame(post.w, post.h, was.f.shift, s.clip?.(C, S.p) || {}); s.frame(Object.assign(f, { dt: 0, real: 0, time: 0, fade: 1 }), S.p, api); s.leave?.(); }
  finally { Object.assign(S, was, { worked: performance.now() }); bodies.haveShadow = false; wake(); }
}

// The way from one scene to the next is a zoom through the sizes between them. The last picture shrinks into the new scene or grows out of the way.
// S.wide is the height of the view, as a power of ten in metres; the marker on the ruler and the scale bar glide along with it.
function depart(s) {
  if (!S.scene || !post?.keep(cw, ch)) return null; const a = SCENES.indexOf(S.scene), b = SCENES.indexOf(s), far = Math.abs((s.mag ?? 12) - (S.scene.mag ?? 12)); $('leap').classList.remove('on'); saying = false;
  return { way: b > a ? 1 : -1, deep: reduced ? 0 : clamp(.42 * far, 1.2, 2.6), z: 0, from: S.wide, dist: 1, now: [1, 1, 1, 0], mid: [.5, .5], told: false };
}
function travel(T, dt, ready, pw, r) {
  T.mid = [.5 + pw / r.width * .46, .5]; if (!ready) { T.z = Math.min(.4 * T.deep, T.z + dt * .22 * T.deep); T.start = T.z; T.now = [Math.exp(-T.way * T.z), 1, 1, .1 * T.deep]; return; }
  const x = S.fade, e = x * x * (3 - 2 * x), z = (T.start ?? 0) + (T.deep - (T.start ?? 0)) * e; T.e = e; T.now = [Math.exp(-T.way * z), Math.exp(T.way * (T.deep - z)), 1 - smooth((x - .08) / .62), .12 * T.deep * 6 * x * (1 - x)];
}
const times = x => { const n = v => (+v.toPrecision(1)).toLocaleString('en-US'); if (x < 1e6) return n(x); for (const [k, w] of [[1e15, 'quadrillion'], [1e12, 'trillion'], [1e9, 'billion'], [1e6, 'million']]) if (x >= k && x < k * 1000) return `${n(x / k)} ${w}`; return '10' + String(Math.round(Math.log10(x))).replace(/\d/g, d => '⁰¹²³⁴⁵⁶⁷⁸⁹'[d]); };
let leapT, saying = false; function leap(T, to) { T.told = true; const d = to - T.from; if (!isFinite(d) || Math.abs(d) < .3) return; const e = $('leap'); e.textContent = `Zooming ${d > 0 ? 'out' : 'in'} ${times(10 ** Math.abs(d))} times`; e.classList.add('on'); saying = true; clearTimeout(leapT); leapT = setTimeout(() => { e.classList.remove('on'); saying = false; }, 2300); }

// A button in an answer. It moves some controls or the camera, and the next press, act(null), puts them back.
function act(a) {
  name(null);
  const s = S.scene, C = s.camera || cam, home = base(s, S.plate), set = (to, time) => { const b = { ...S.tween?.b }; for (const k in to) if (typeof to[k] === 'number') b[k] = to[k]; else { S.p[k] = to[k]; s.change?.(k, S.p, api); } S.tween = { a: { ...S.p }, b, s: 0, time }; sync(); };
  if (a?.run) { if (S.paused) playing(true); return s.acts[a.run](S.p, api); }
  const old = S.held; S.held = a; const back = {}; for (const k in { ...old?.from, ...old?.p }) back[k] = home[k]; if (old?.cam && !a?.cam) C.set(s.plates[S.plate].cam || {});
  if (!a) return set(back); Object.assign(S.p, a.from); if (a.cam) C.set({ ...s.plates[S.plate].cam, ...a.cam }); set({ ...back, ...a.p }, a.time);
}
// Direction of the line of sight through a spot on the screen, and what it meets
const ray = n => { const f = S.f, x = (n[0] - f.shift[0]) * f.tan * f.w / f.h, y = (n[1] - f.shift[1]) * f.tan; return V.norm([0, 1, 2].map(i => f.x[i] * x + f.y[i] * y - f.z[i])); };
const api = { start: s => S.scene === s ? { p: S.p, plate: S.plate } : { p: base(s, 0), plate: 0 }, get g() { return g; }, get post() { return post; }, get bodies() { return bodies; }, S, cam, sync, go, len, act, ray, point: n => bodies.point(S.f, n) };

// ---- frame loop --------------------------------------------------------------------------------------------
let last = 0, factT = 0, cw = 0, ch = 0, idle = 0, seen = null;
const BUDGET = 3.4e6; // most pixels in the finished picture; above this a screen's extra sharpness cannot be seen in a moving picture
const Q = { ms: 16, slow: 0, fast: 0, up: 0, was: 0 }; // automatic quality: each scene keeps its own level and ceiling
function tune(raw, now, s) {
  const q = S.level[s.id] ??= { at: Math.min(1, S.start ?? 1, Math.sqrt(1.5e6 / (cw * ch))), cap: 1 }; S.quality = q.at; if (raw > 250 || S.fade < 1 || now - S.worked < 400) return; Q.ms += (raw - Q.ms) * .12;
  if (Q.ms > 18) { Q.fast = 0; Q.slow += Q.ms > 21 ? 2 : 1; if (Q.slow > 28) { if (now - Q.up < 3000) q.cap = Q.was; q.at = Math.max(.3, q.at * clamp(Math.sqrt(15 / Q.ms), .7, .94)); S.start = q.at; Q.slow = 0; Q.ms = 16; } }
  else { Q.slow = Math.max(0, Q.slow - 1); if (Q.ms < 17.1 && q.at < q.cap - .01 && ++Q.fast > 150) { Q.was = q.at; q.at = Math.min(q.cap, q.at * 1.1); Q.up = now; Q.fast = 0; } }
  S.quality = q.at;
}
export const wake = () => { idle = 0; };
for (const e of ['pointerdown', 'wheel', 'keydown', 'input', 'click', 'resize', 'hashchange', 'visibilitychange']) addEventListener(e, wake, { capture: true, passive: true });
function size() { const r = canvas.getBoundingClientRect(), d = Math.min(devicePixelRatio || 1, 2, Math.max(1, Math.sqrt(BUDGET / Math.max(1, r.width * r.height)))), w = Math.max(2, Math.round(r.width * d)), h = Math.max(2, Math.round(r.height * d)); if (w !== cw || h !== ch) { canvas.width = cw = w; canvas.height = ch = h; } const q = S.quality; post.size(Math.max(16, Math.round(w * q)), Math.max(16, Math.round(h * q)), w, h); return r; }
function tick(now) {
  requestAnimationFrame(tick); const raw = now - last; last = now; const dt = clamp(raw / 1000, 0, .05), s = S.scene; if (!s || document.hidden) return;
  if (!S.ready.has(s)) { if (S.trip) { const r = size(); travel(S.trip, dt, false, innerWidth > 1000 ? 400 : 0, r); post.wait(S.trip, [1, 3, 5].map(i => parseInt(s.bg.slice(i, i + 2), 16) / 255), cw, ch); } return; }
  if (idle > 120 && !S.tween && S.fade >= 1) return; // nothing has moved for two seconds: keep the finished picture and let the machine rest
  const r = size(); if (S.auto) tune(raw, now, s);
  const wide = innerWidth > 1000, pw = wide ? 400 : 0;
  if (S.tween) { const T = S.tween; T.s += dt / (T.time || 1.8); const e = smooth(T.s); for (const k in T.b) if (typeof T.b[k] === 'number' && typeof T.a[k] === 'number') S.p[k] = T.a[k] + (T.b[k] - T.a[k]) * e; if (T.s >= 1) S.tween = null; sync(); }
  let T = S.trip; S.fade = Math.min(1, S.fade + dt * (T && !reduced ? 1.15 - .2 * T.deep : 1.6)); if (T && S.fade >= 1) { T = S.trip = null; post.arrived(); } if (T) travel(T, dt, true, pw, r); const run = S.paused ? 0 : dt; S.t += run;
  const C = s.camera || cam; if (reduced) C.spin = 0; C.step(dt);
  const shift = [pw / r.width * .92, 0], free = (r.width - pw) / r.height, rest = C.at?.dist; if (T && C === cam) { const d = clamp(rest / T.now[1], Math.min(rest, Math.max(cam.min * 1.05, rest * .4)), Math.max(rest, Math.min(cam.max, rest * 1.8))); T.dist = d / rest; T.now[1] *= T.dist; C.at.dist = d; } // part of the zoom is the camera really moving
  const f = C.frame(post.w, post.h, shift, s.clip?.(C, S.p) || {}, Math.max(1, 1.12 / free)); if (T && C === cam) C.at.dist = rest;
  const v = f.vp; idle = (S.paused || s.rest?.(S.plate, S.p)) && seen && v.every((x, i) => Math.abs(x - seen[i]) <= 1e-5 * (Math.abs(x) + 1e-6)) ? idle + 1 : 0; seen = v;
  S.f = f; Object.assign(f, { dt: run, real: dt, time: S.t, fade: T ? 1 : S.fade }); s.frame(f, S.p, api);
  post.run(f, { ...s.look, ...(s.lookAt?.(S.p, f)) }, cw, ch, T); overlay(f, r, s, now);
}
function overlay(f, r, s, now) {
  const T = S.trip, own = s.metresPerPixel ? s.metresPerPixel(f, r.height, S.p) : 2 * f.dist * f.tan * s.unit / (T?.dist || 1) / r.height, to = Math.log10(own * r.height), sc = $('scale'); if (T && !T.told) leap(T, to);
  S.wide = !T || reduced ? to : isFinite(T.from) && isFinite(to) ? T.from + (to - T.from) * T.e : T.e < .5 ? T.from : to; const mpp = 10 ** S.wide / r.height;
  if (mpp && isFinite(mpp)) { const t = mpp * (innerWidth > 1000 ? 170 : 110), e = 10 ** Math.floor(Math.log10(t)), m = t / e >= 5 ? 5 * e : t / e >= 2 ? 2 * e : e; sc.firstChild.style.width = m / mpp + 'px'; const tx = len(m); if (sc.lastChild.textContent !== tx) sc.lastChild.textContent = tx; sc.hidden = false; }
  else sc.hidden = true;
  const nd = $('needle'); if (nd) { const l = S.wide; nd.style.opacity = isFinite(l) ? 1 : 0; if (isFinite(l)) nd.setAttribute('transform', `translate(${$('ruler').X(clamp(l, L0, L1))} 0)`); }
  const mt = $('meter'), mx = mt.offsetLeft - 18, my = mt.offsetTop - 10;
  for (const d of $('labels').children) {
    const q = d.q, at = typeof q.at === 'function' ? q.at(S.p, f, s) : q.at, c = at && M.apply(f.vp, at); let on = c && c[3] > 0 && S.fade > .9 && !cam.fly && !(saying && innerWidth <= 1000) && (!q.when || q.when(S.p)) && (!$('labels').pin || d.classList.contains('pin'));
    if (c && c[3] > 0) {
      const x = (c[0] / c[3] * .5 + .5) * r.width, y = (.5 - c[1] / c[3] * .5) * r.height, sp = d.firstChild, w = d.w ||= sp.offsetWidth, h = d.h ||= sp.offsetHeight, l = x + d.lx - (d.lx < 0 ? w : 0), t = y + d.ly - h / 2;
      const sx = clamp(l, 6, r.width - w - 6) - l, sy = clamp(t, 6, r.height - h - 6) - t; if (l + sx + w > mx && t + sy + h > my || x < 0 || x > r.width || y < 0 || y > r.height) on = false;
      if (d.sx !== (d.sx = Math.round(sx)) | d.sy !== (d.sy = Math.round(sy))) { sp.style.marginLeft = d.lx < 0 ? '' : d.sx + 'px'; sp.style.marginRight = d.lx < 0 ? -d.sx + 'px' : ''; sp.style.marginTop = d.sy + 'px'; }
      d.style.transform = `translate(${x}px,${y}px)`;
    }
    d.style.opacity = on ? 1 : 0;
  }
  if (now - factT > 120) { factT = now; for (const d of $('labels').children) d.live?.(); const c = typeof s.clock === 'function' ? s.clock(S.p, S.plate) : s.clock; if ($('clock').textContent !== c) $('clock').textContent = c || ''; $('play').style.visibility = s.still ? 'hidden' : '';
    const F = s.facts ? s.facts(S.p, S.plate) : [], dl = $('facts'); for (const e of document.querySelectorAll('#ask [open] .show')) { const v = F.find(x => x[0] === e.fact), t = v ? `${v[0]}: ${v[1]}` : ''; if (e.textContent !== t) e.textContent = t; }
    const key = S.scene.id + S.plate + F.map(x => x[0]).join(); if (dl.key !== key) { dl.key = key; dl.replaceChildren(...F.flatMap(x => { const a = document.createElement('dt'), b = document.createElement('dd'); a.textContent = x[0]; return [a, b]; })); } F.forEach((x, i) => { const e = dl.children[i * 2 + 1]; if (e.textContent !== x[1]) e.textContent = x[1]; }); }
}

// ---- input -------------------------------------------------------------------------------------------------
const pts = new Map(); let moved = 0, pinch = 0;
canvas.onpointerdown = e => { canvas.setPointerCapture(e.pointerId); pts.set(e.pointerId, [e.clientX, e.clientY]); moved = 0; };
canvas.onpointermove = e => {
  const o = pts.get(e.pointerId); if (!o) return; const h = canvas.clientHeight, dx = (e.clientX - o[0]) / h, dy = (e.clientY - o[1]) / h; moved += Math.abs(dx) + Math.abs(dy); const C = S.scene.camera || cam;
  if (pts.size === 2) { pts.set(e.pointerId, [e.clientX, e.clientY]); const [a, b] = [...pts.values()], d = Math.hypot(a[0] - b[0], a[1] - b[1]); if (pinch) C.zoom(pinch / d); pinch = d; C.pan?.(dx / 2, dy / 2); return; }
  pts.set(e.pointerId, [e.clientX, e.clientY]); if (e.shiftKey || e.buttons & 2) C.pan?.(dx, dy); else C.drag(dx, dy);
};
canvas.onpointerup = canvas.onpointercancel = e => { if (moved < .006 && pts.size === 1 && e.type === 'pointerup' && S.f && S.ready.has(S.scene)) { const r = canvas.getBoundingClientRect(), n = [(e.clientX - r.left) / r.width * 2 - 1, 1 - (e.clientY - r.top) / r.height * 2]; name(S.scene.what?.(n, S.p, api), n); learned(); } pts.delete(e.pointerId); pinch = 0; };
canvas.oncontextmenu = e => e.preventDefault();
canvas.addEventListener('wheel', e => { e.preventDefault(); (S.scene.camera || cam).zoom(Math.exp(clamp(e.deltaY, -80, 80) * (e.ctrlKey ? .012 : .0022))); }, { passive: false });
const playing = on => { S.paused = !on; $('play').classList.toggle('off', !on); $('play').setAttribute('aria-label', on ? 'Pause time' : 'Run time'); };
$('play').onclick = () => playing(S.paused);
addEventListener('keydown', e => { if (e.target.matches('input')) return; const n = S.scene?.plates.length; if (S.front && e.key.startsWith('Arrow')) return; const k = SCENES.indexOf(S.scene), next = SCENES[(k + 1) % SCENES.length], prev = SCENES[k - 1];
  if (e.key === 'ArrowRight') S.plate < n - 1 ? go(S.scene.id, S.plate + 1) : go(next.id); else if (e.key === 'ArrowLeft') S.plate > 0 ? go(S.scene.id, S.plate - 1) : prev && go(prev.id, prev.plates.length - 1); else if (e.key === ' ' && !e.target.matches('button,summary')) { e.preventDefault(); playing(S.paused); } });
const route = () => { const m = location.hash.slice(1).match(/^(.*?)(?:-(\d))?$/), s = SCENES.find(x => x.id === m[1]); go(s ? s.id : SCENES[S.home].id, s && m[2] ? m[2] - 1 : 0, false, !s); };
$('brand').onclick = () => go(SCENES[S.home].id, 0, false, true);
addEventListener('hashchange', route); addEventListener('resize', ruler);
canvas.addEventListener('webglcontextlost', () => { $('load').classList.remove('done'); $('loadtext').textContent = 'The graphics driver restarted. Reload the page to continue.'; });

S.home = Math.max(0, SCENES.findIndex(s => s.home));
try { g = new GPU(canvas); post = new Post(g); bodies = new Bodies(g); playing(!S.paused); route(); requestAnimationFrame(tick); }
catch (e) { $('loadtext').textContent = e.message; $('bar').hidden = true; uncover(true); console.error(e); }
globalThis.gnostic = { S, go, cam, api, SCENES };
try { sessionStorage.removeItem('tries'); } catch { }
