import { GPU, V, M, clamp, smooth } from './gl.js';
import { Post } from './post.js';
import { Bodies } from './bodies.js';
import { Camera } from './camera.js';
import { SCENES } from './scenes/index.js';

const $ = id => document.getElementById(id), canvas = $('view'), root = document.documentElement;
const reduced = matchMedia('(prefers-reduced-motion:reduce)').matches;
const S = { scene: null, plate: 0, p: {}, tween: null, t: 0, paused: reduced, fade: 0, quality: 1, auto: true, ms: 16, ready: new Set() };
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
  SCENES.forEach((s, i) => { if (s.mag == null) return; const x0 = pad + cw * (i + .5), x1 = X(s.mag), on = s === S.scene; h += `<path d="M${x0} 42C${x0} ${y - 8} ${x1} 46 ${x1} ${y}" fill="none" stroke="currentColor" stroke-width="${on ? 1.6 : 1}" opacity="${on ? .95 : .32}"/><circle cx="${x1}" cy="${y}" r="2.6" fill="currentColor"/>`; });
  h += `<path id="needle" d="M0 ${y - 11}V${y + 8}" stroke="var(--acc)" stroke-width="3"/>`;
  nav.firstChild.innerHTML = h; nav.X = X;
}
function panel() {
  const s = S.scene, pl = s.plates[S.plate];
  $('field').textContent = s.field; $('title').textContent = s.title;
  const st = $('steps'); if (st.scene !== s) { st.scene = s; st.replaceChildren(...s.plates.map((q, i) => { const b = document.createElement('button'); b.textContent = q.title; b.onclick = () => go(s.id, i); return b; })); }
  [...st.children].forEach((b, i) => { b.setAttribute('aria-current', i === S.plate); if (i === S.plate && innerWidth <= 1000) st.scrollTo({ left: b.offsetLeft - 40, behavior: 'smooth' }); });
  $('text').innerHTML = pl.text; $('real').lastElementChild.innerHTML = s.real;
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
  const lb = $('labels'); lb.replaceChildren(...(pl.labels || []).map(q => { const d = document.createElement('div'), sp = document.createElement('span'); sp.textContent = q.text; d.append(sp); const a = (q.a ?? -30) * Math.PI / 180, l = (q.l ?? 44) * (innerWidth > 1000 ? 1 : .6); d.lx = Math.cos(a) * l; d.ly = Math.sin(a) * l; d.style.cssText = `--a:${a}rad;--l:${l}px;--x:${Math.cos(a) * l}px;--y:${Math.sin(a) * l}px;opacity:0`; if (Math.cos(a) < 0) d.className = 'l'; d.q = q; return d; }));
  $('facts').key = ''; sync(); ruler();
  document.querySelectorAll('#ruler .names button').forEach(b => { const on = b.id === 'go-' + s.id; b.setAttribute('aria-current', on); if (on && innerWidth <= 1000) b.parentNode.scrollTo({ left: b.offsetLeft - innerWidth / 2 + b.offsetWidth / 2, behavior: 'smooth' }); });
}
const sync = () => [...$('controls').children].forEach(c => c.sync());
function paint(s) { const st = root.style; st.setProperty('--bg', s.bg); st.setProperty('--acc', s.accent); root.classList.toggle('pale', !!s.pale); }

// ---- moving between scenes and parts -----------------------------------------------------------------------
export async function go(id, plate = 0, jump = false) {
  const s = SCENES.find(x => x.id === id) || SCENES[S.home]; plate = clamp(plate, 0, s.plates.length - 1); const pl = s.plates[plate], fresh = s !== S.scene; let q = {}; for (let i = 0; i <= plate; i++) Object.assign(q, s.plates[i].p); q = { ...s.p, ...q };
  const h = '#' + s.id + (plate ? '-' + (plate + 1) : ''); if (location.hash !== h) history.replaceState(null, '', h);
  S.plate = plate;
  if (fresh) { S.scene?.leave?.(); S.scene = s; S.fade = 0; S.t = 0; S.p = { ...q }; S.tween = null; paint(s); post && (post.reset = true); bodies && (bodies.haveShadow = false); $('load').classList.remove('done'); }
  else { S.tween = jump ? null : { a: { ...S.p }, b: q, s: 0 }; if (jump) S.p = { ...q }; for (const k in q) if (typeof q[k] !== 'number') S.p[k] = q[k]; }
  cam.min = s.min ?? .01; cam.max = s.max ?? 1e5; panel(); s.change?.('*', { ...q }, api); (s.camera || cam).set(pl.cam || {}, fresh || jump); $('panel').scrollTop = 0;
  if (!S.ready.has(s)) {
    const bar = $('bar').firstChild; bar.style.width = '2%'; $('loadtext').textContent = s.loading || 'Preparing';
    try { s.loadingP ??= s.init(api, f => { if (S.scene === s) bar.style.width = clamp(f) * 100 + '%'; }); await s.loadingP; S.ready.add(s); if (S.scene === s) { (s.camera || cam).set(s.plates[S.plate].cam || {}, true); sync(); } }
    catch (e) { console.error(e); if (S.scene === s) $('loadtext').textContent = 'This scene could not start: ' + e.message.slice(0, 200); return; }
  }
  if (S.scene === s) $('load').classList.add('done');
}
const api = { get g() { return g; }, get post() { return post; }, get bodies() { return bodies; }, S, cam, sync, go, len };

// ---- frame loop --------------------------------------------------------------------------------------------
let last = 0, slow = 0, factT = 0, cw = 0, ch = 0;
function size() { const r = canvas.getBoundingClientRect(), d = Math.min(devicePixelRatio || 1, 2), w = Math.max(2, Math.round(r.width * d)), h = Math.max(2, Math.round(r.height * d)); if (w !== cw || h !== ch) { canvas.width = cw = w; canvas.height = ch = h; } const q = S.quality * (S.scene?.cost ?? 1); post.size(Math.max(16, Math.round(w * q)), Math.max(16, Math.round(h * q))); return r; }
function tick(now) {
  requestAnimationFrame(tick); const raw = now - last; last = now; const dt = clamp(raw / 1000, 0, .05), s = S.scene; if (!s || !S.ready.has(s) || document.hidden) return;
  if (S.auto) { S.ms += (Math.min(raw, 200) - S.ms) * .06; if (S.ms > 26) { if (++slow > 40) { S.quality = Math.max(.35, S.quality * .82); slow = 0; S.ms = 16; } } else slow = Math.max(0, slow - 2); }
  const r = size(), wide = innerWidth > 1000, pw = wide ? 400 : 0;
  if (S.tween) { const T = S.tween; T.s += dt / 1.8; const e = smooth(T.s); for (const k in T.b) if (typeof T.b[k] === 'number' && typeof T.a[k] === 'number') S.p[k] = T.a[k] + (T.b[k] - T.a[k]) * e; if (T.s >= 1) S.tween = null; sync(); }
  S.fade = Math.min(1, S.fade + dt * 1.6); const run = S.paused ? 0 : dt; S.t += run;
  const C = s.camera || cam; if (reduced) C.spin = 0; C.step(dt);
  const shift = [pw / r.width * .92, 0], free = (r.width - pw) / r.height, f = C.frame(post.w, post.h, shift, s.clip?.(C, S.p) || {}, Math.max(1, 1.12 / free));
  Object.assign(f, { dt: run, real: dt, time: S.t, fade: S.fade }); s.frame(f, S.p, api);
  post.run(f, { ...s.look, ...(s.lookAt?.(S.p, f)) }, cw, ch); overlay(f, r, s, now);
}
function overlay(f, r, s, now) {
  const mpp = s.metresPerPixel ? s.metresPerPixel(f, r.height, S.p) : 2 * f.dist * f.tan * s.unit / r.height, sc = $('scale');
  if (mpp && isFinite(mpp)) { const t = mpp * (innerWidth > 1000 ? 170 : 110), e = 10 ** Math.floor(Math.log10(t)), m = t / e >= 5 ? 5 * e : t / e >= 2 ? 2 * e : e; sc.firstChild.style.width = m / mpp + 'px'; const tx = len(m); if (sc.lastChild.textContent !== tx) sc.lastChild.textContent = tx; sc.style.visibility = ''; }
  else sc.style.visibility = 'hidden';
  const nd = $('needle'); if (nd) { const l = mpp ? Math.log10(mpp * r.height) : NaN; nd.style.opacity = isFinite(l) ? 1 : 0; if (isFinite(l)) nd.setAttribute('transform', `translate(${$('ruler').X(clamp(l, L0, L1))} 0)`); }
  const mt = $('meter'), mx = mt.offsetLeft - 18, my = mt.offsetTop - 10;
  for (const d of $('labels').children) {
    const q = d.q, at = typeof q.at === 'function' ? q.at(S.p, f, s) : q.at, c = at && M.apply(f.vp, at); let on = c && c[3] > 0 && S.fade > .9 && !cam.fly && (!q.when || q.when(S.p));
    if (c && c[3] > 0) {
      const x = (c[0] / c[3] * .5 + .5) * r.width, y = (.5 - c[1] / c[3] * .5) * r.height, sp = d.firstChild, w = d.w ||= sp.offsetWidth, h = d.h ||= sp.offsetHeight, l = x + d.lx - (d.lx < 0 ? w : 0), t = y + d.ly - h / 2;
      const sx = clamp(l, 6, r.width - w - 6) - l, sy = clamp(t, 6, r.height - h - 6) - t; if (l + sx + w > mx && t + sy + h > my || x < 0 || x > r.width || y < 0 || y > r.height) on = false;
      if (d.sx !== (d.sx = Math.round(sx)) | d.sy !== (d.sy = Math.round(sy))) { sp.style.marginLeft = d.lx < 0 ? '' : d.sx + 'px'; sp.style.marginRight = d.lx < 0 ? -d.sx + 'px' : ''; sp.style.marginTop = d.sy + 'px'; }
      d.style.transform = `translate(${x}px,${y}px)`;
    }
    d.style.opacity = on ? 1 : 0;
  }
  if (now - factT > 120) { factT = now; const c = typeof s.clock === 'function' ? s.clock(S.p, S.plate) : s.clock; if ($('clock').textContent !== c) $('clock').textContent = c || ''; $('play').style.visibility = s.still ? 'hidden' : '';
    const F = s.facts ? s.facts(S.p, S.plate) : [], dl = $('facts'), key = S.scene.id + S.plate + F.map(x => x[0]).join(); if (dl.key !== key) { dl.key = key; dl.replaceChildren(...F.flatMap(x => { const a = document.createElement('dt'), b = document.createElement('dd'); a.textContent = x[0]; return [a, b]; })); } F.forEach((x, i) => { const e = dl.children[i * 2 + 1]; if (e.textContent !== x[1]) e.textContent = x[1]; }); }
}

// ---- input -------------------------------------------------------------------------------------------------
const pts = new Map(); let moved = 0, pinch = 0;
canvas.onpointerdown = e => { canvas.setPointerCapture(e.pointerId); pts.set(e.pointerId, [e.clientX, e.clientY]); moved = 0; };
canvas.onpointermove = e => {
  const o = pts.get(e.pointerId); if (!o) return; const h = canvas.clientHeight, dx = (e.clientX - o[0]) / h, dy = (e.clientY - o[1]) / h; moved += Math.abs(dx) + Math.abs(dy); const C = S.scene.camera || cam;
  if (pts.size === 2) { pts.set(e.pointerId, [e.clientX, e.clientY]); const [a, b] = [...pts.values()], d = Math.hypot(a[0] - b[0], a[1] - b[1]); if (pinch) C.zoom(pinch / d); pinch = d; C.pan?.(dx / 2, dy / 2); return; }
  pts.set(e.pointerId, [e.clientX, e.clientY]); if (e.shiftKey || e.buttons & 2) C.pan?.(dx, dy); else C.drag(dx, dy);
};
canvas.onpointerup = canvas.onpointercancel = e => { if (moved < .006 && pts.size === 1 && e.type === 'pointerup') { const r = canvas.getBoundingClientRect(); S.scene.click?.([(e.clientX - r.left) / r.width * 2 - 1, 1 - (e.clientY - r.top) / r.height * 2], S.p, api); } pts.delete(e.pointerId); pinch = 0; };
canvas.oncontextmenu = e => e.preventDefault();
canvas.addEventListener('wheel', e => { e.preventDefault(); (S.scene.camera || cam).zoom(Math.exp(clamp(e.deltaY, -80, 80) * (e.ctrlKey ? .012 : .0022))); }, { passive: false });
const playing = on => { S.paused = !on; $('play').classList.toggle('off', !on); $('play').setAttribute('aria-label', on ? 'Pause time' : 'Run time'); };
$('play').onclick = () => playing(S.paused);
addEventListener('keydown', e => { if (e.target.matches('input')) return; const n = S.scene?.plates.length; if (e.key === 'ArrowRight' && S.plate < n - 1) go(S.scene.id, S.plate + 1); else if (e.key === 'ArrowLeft' && S.plate > 0) go(S.scene.id, S.plate - 1); else if (e.key === ' ' && !e.target.matches('button,summary')) { e.preventDefault(); playing(S.paused); } });
const route = () => { const m = location.hash.slice(1).match(/^(.*?)(?:-(\d))?$/), s = SCENES.find(x => x.id === m[1]); go(s ? s.id : SCENES[S.home].id, s && m[2] ? m[2] - 1 : 0); };
addEventListener('hashchange', route); addEventListener('resize', ruler);
canvas.addEventListener('webglcontextlost', () => { $('load').classList.remove('done'); $('loadtext').textContent = 'The graphics driver restarted. Reload the page to continue.'; });

S.home = Math.max(0, SCENES.findIndex(s => s.home));
try { g = new GPU(canvas); post = new Post(g); bodies = new Bodies(g); playing(!S.paused); route(); requestAnimationFrame(tick); }
catch (e) { $('loadtext').textContent = e.message; $('bar').hidden = true; console.error(e); }
globalThis.gnostic = { S, go, cam, api, SCENES };
try { sessionStorage.removeItem('tries'); } catch { }
