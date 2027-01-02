// The teaching side of the page: questions whose buttons act on the view, words that explain themselves, names for what you click, the way on.
import { LESSONS, WORDS } from './lessons.js';
const $ = id => document.getElementById(id), el = (tag, cls, text) => { const e = document.createElement(tag); if (cls) e.className = cls; if (text != null) e.textContent = text; return e; };
const touch = matchMedia('(pointer:coarse)').matches;

// ---- words with a definition: the first use of each, in the text and in every answer ----------------------------
const box = $('word'); let open = null;
function shut() { if (!open) return; open.setAttribute('aria-expanded', false); open = null; box.hidden = true; }
function explain(b, def) {
  if (open === b) return shut(); shut(); open = b; b.setAttribute('aria-expanded', true); box.textContent = def; box.hidden = false;
  const r = b.getBoundingClientRect(), w = box.offsetWidth, h = box.offsetHeight; box.style.left = Math.max(12, Math.min(innerWidth - w - 12, r.left - 8)) + 'px'; box.style.top = (r.bottom + h + 16 < innerHeight ? r.bottom + 7 : r.top - h - 7) + 'px';
}
addEventListener('pointerdown', e => { if (open && !e.target.closest('.word')) shut(); }, true); addEventListener('keydown', e => { if (e.key === 'Escape') { shut(); name(null); } }); $('panel').addEventListener('scroll', shut, { passive: true, capture: true });
function mark(root, scene, most = 3) {
  for (const [re, def, only] of WORDS) {
    if (!most) return; if (only && only !== scene) continue; const walk = document.createTreeWalker(root, NodeFilter.SHOW_TEXT); let t, m;
    while ((t = walk.nextNode())) { if (t.parentElement.closest('a,button')) continue; if ((m = re.exec(t.data))) { const mid = t.splitText(m.index), b = el('button', 'word', m[0]); mid.splitText(m[0].length); b.type = 'button'; b.setAttribute('aria-expanded', false); b.onclick = () => explain(b, def); mid.replaceWith(b); most--; break; } }
  }
}

// ---- text and questions of one part ----------------------------------------------------------------------------
export function lesson(s, i, api) {
  shut(); const L = LESSONS[s.id][i], ask = $('ask'); $('text').innerHTML = L.text; mark($('text'), s.id); let held = null;
  ask.replaceChildren(...L.ask.map(([q, a, ...acts]) => {
    const d = el('details'), body = el('div'); d.name = 'ask'; d.append(el('summary', '', q), body); body.innerHTML = a; mark(body, s.id);
    if (acts.length) { const row = el('p', 'acts'); for (const [label, act] of acts) { const b = el('button', 'act', label); b.type = 'button';
      if (!act.run) b.setAttribute('aria-pressed', false);
      b.onclick = () => {
        if (act.run) return api.act(act);
        const on = held !== b; if (held) { held.setAttribute('aria-pressed', false); held.textContent = held.label; }
        api.act(on ? act : null); held = on ? b : null; b.label = label; b.setAttribute('aria-pressed', on); b.textContent = on ? 'Put it back' : label; };
      row.append(b); } body.append(row); const f = acts.find(x => x[1].show)?.[1].show; if (f) { const e = el('p', 'show'); e.fact = f; body.append(e); } }
    d.ontoggle = () => { shut(); if (d.open) d.scrollIntoView({ block: 'nearest', behavior: 'smooth' }); }; return d; }));
}

// ---- the way on ------------------------------------------------------------------------------------------------
export function onward(scenes, s, i, go) {
  const b = $('next'), k = scenes.indexOf(s), n = scenes[(k + 1) % scenes.length]; b.replaceChildren();
  if (i < s.plates.length - 1) { b.append(el('span', '', 'Next'), el('b', '', s.plates[i + 1].title)); b.onclick = () => go(s.id, i + 1); }
  else { b.append(el('span', '', k === scenes.length - 1 ? 'Back to the smallest' : 'Next scene'), el('b', '', n.name)); b.onclick = () => go(n.id); }
}

// ---- the first page --------------------------------------------------------------------------------------------
export function welcome(scenes, s, go) {
  shut(); $('title').textContent = 'Ten things, at their real size'; $('ask').replaceChildren();
  $('text').innerHTML = `<p>From a hydrogen atom to a black hole. Each scene is worked out live in your browser from the laws the thing obeys, or drawn from measurements of the thing itself.</p><p>Every part says what you are looking at and answers the questions it raises. Many answers have a button that changes the scene, so you can see for yourself. At the end of each is a note on what is real in the picture and what is not.</p><p>The motor on this page is one molecule, from a living cell.</p>`;
  const row = el('p', 'acts'), a = el('button', 'act first', 'Start from the smallest'), b = el('button', 'act', 'Look at this one'); a.type = b.type = 'button'; a.onclick = () => go(scenes[0].id); b.onclick = () => go(s.id); row.append(a, b);
  const more = el('p'), way = el('p', 'acts'), c = el('a', 'act', 'Go to the bench'); more.textContent = 'There is also a bench. Put things made of real materials on it, heat them, melt them, drop them, knock on them, cut them open. Let ice melt in a glass of water, or send sunlight through a prism. Look at it all by light, by heat, by X‑rays or by laser.'; c.href = 'engine/'; way.append(c); $('text').append(row, more, way);
}

// ---- how to use the view, shown once for each scene ------------------------------------------------------------
const seen = new Set(); try { JSON.parse(localStorage.getItem('seen') || '[]').forEach(x => seen.add(x)); } catch { }
let timer; export function hint(s) {
  const h = $('hint'); clearTimeout(timer); h.classList.remove('on'); if (!s?.hint || seen.has(s.id)) return;
  h.textContent = touch ? s.hint.replace(/\bClick\b/g, 'Tap').replace(/\bscroll\b/g, 'pinch') : s.hint; h.classList.add('on'); h.scene = s.id; timer = setTimeout(learned, 16000);
}
export function learned() { const h = $('hint'); if (!h.classList.contains('on')) return; h.classList.remove('on'); seen.add(h.scene); try { localStorage.setItem('seen', JSON.stringify([...seen])); } catch { } }

// ---- the name of what you clicked: { at, name, text } from the scene ------------------------------------------
export function name(w, ndc) { // clicking the same spot again takes the name away
  const L = $('labels'), old = L.querySelector('.pin'); old?.remove(); L.pin = false; $('said').textContent = ''; if (!w || old && Math.hypot(old.n[0] - ndc[0], old.n[1] - ndc[1]) < .03) return;
  const d = el('div', 'pin'), sp = el('span'), t = el('em', '', typeof w.text === 'function' ? w.text() : w.text); sp.append(el('b', '', w.name), t); d.append(sp);
  const a = (ndc[0] > .35 ? (ndc[1] > 0 ? 150 : -150) : ndc[1] > 0 ? 30 : -30) * Math.PI / 180, l = innerWidth > 1000 ? 54 : 30; d.lx = Math.cos(a) * l; d.ly = Math.sin(a) * l; if (d.lx < 0) d.classList.add('l');
  d.style.cssText = `--a:${a}rad;--l:${l}px;--x:${d.lx}px;--y:${d.ly}px;opacity:0`; d.q = { at: w.at }; if (typeof w.text === 'function') d.live = () => { const s = w.text(); if (t.textContent !== s) t.textContent = s; };
  d.n = ndc; L.pin = true; L.append(d); $('said').textContent = `${w.name}. ${t.textContent}`;
}
