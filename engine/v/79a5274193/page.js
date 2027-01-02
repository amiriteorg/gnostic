import init, { Engine, materials } from './gnostic_bench.js';
import { SCENES, THINGS } from './scenes.js';

const $ = s => document.querySelector(s), view = $('#view'), box = $('#world');
const make = (tag, props = {}, ...kids) => { const e = Object.assign(document.createElement(tag), props); e.append(...kids); return e; };
const say = x => $('#load').replaceChildren(...$('#load').querySelectorAll('img'), ...[].concat(x).map(t => make('p', { textContent: t })));
const C = k => k - 273.15, whole = new Intl.NumberFormat('en', { maximumFractionDigits: 0 }), few = new Intl.NumberFormat('en', { maximumSignificantDigits: 3 });
const degrees = k => `${whole.format(Math.round(C(k)) || 0).replace('-', '−')} °C`;
let engine, known, now, scene = 0, chosen = -1, tool = 'look', watts = 400, newtons = 100, kev = 80, speed = 1, cutting = 0, leans = 0;

// ---- the bench as text: every control changes a line of it, and the engine reads it again
const lines = () => box.value.split('\n');
const words = l => l.replace(/[,×]/g, m => m === ',' ? ' ' : ' x ').split(/\s+/).filter(Boolean);
const UNITS = ['m', 'cm', 'mm', 'um', 'µm'], ENDS = ['left', 'right', 'front', 'back', 'bottom', 'top'];
function parts(line) { // where the material and the temperature at the start stand
  const w = words(line), u = w.findIndex(x => UNITS.includes(x)), two = known.find(m => m.name.toLowerCase() === `${w[u + 1]} ${w[u + 2]}`.toLowerCase());
  const warm = w.findIndex((x, i) => i > u && /^-?[\d.]+$/.test(x) && /^(°?C|K)$/.test(w[i + 1] || '') && !ENDS.includes(w[i - 1]));
  return { w, u, many: two ? 2 : 1, warm };
}
function put(i, change) { const l = lines(), p = parts(l[i]); change(p); l[i] = p.w.join(' '); box.value = l.join('\n'); return reread(); }
const word = (w, key, ...values) => { const i = w.indexOf(key); if (i < 0) w.push(key, ...values); else w.splice(i + 1, values.length, ...values); };
function reread(fit = false) {
  try { engine.read(box.value); } catch (e) { $('#wrong').textContent = e; $('#words').open = true; return false; }
  $('#wrong').textContent = ''; $('#pin').hidden = true; taps = []; queued = null; tune(); if (fit) engine.fit(); if (cutting) engine.cut(1 - 2 * cutting); tell(true); return true;
}

// ---- sound: a worker of its own works out how everything rings; it feeds the speaker, and it tells the laser what swings
let ear = null, hearing = false, lasing = false;
function ears() {
  if (ear) return; const worker = new Worker(new URL('./sound.js', import.meta.url), { type: 'module' });
  ear = { ctx: null, worker, tones: [], loud: 0, more: true, deaf: false, n: 0 };
  worker.onmessage = ({ data: d }) => {
    if (d.loud != null) ear.loud = Math.max(d.loud, ear.loud * .97); else if (d.n !== ear.n) return;
    else if (d.tones) { ear.tones = JSON.parse(d.tones); ear.more = d.more; if (!d.more) listening(); if (lasing) offer(); }
    else if (d.shape) engine.shape(d.body, d.tone, d.shape); else engine.swing(d.swings);
  };
  tune();
}
async function listen(on) {
  if (on && navigator.userActivation && !navigator.userActivation.hasBeenActive) return;
  hearing = on; $('#sound').setAttribute('aria-pressed', on); level();
  if (on) { if (!ear) ears(); else if (ear.more) wait(); }
  if (on && !ear.ctx) {
    const ctx = ear.ctx = new AudioContext({ latencyHint: 'interactive' }), worker = ear.worker; worker.postMessage({ rate: ctx.sampleRate });
    await ctx.audioWorklet.addModule(new URL('./speaker.js', import.meta.url));
    const node = new AudioWorkletNode(ctx, 'speaker', { numberOfInputs: 0, outputChannelCount: [2] }), { port1, port2 } = new MessageChannel();
    node.port.postMessage(port1, [port1]); worker.postMessage({ speaker: port2 }, [port2]); node.connect(ctx.destination);
  }
  if (on) { ear.ctx.resume(); engine.news(); } else if (ear) { queued = null; ear.ctx?.suspend(); listening(); }
  watched();
}
// Tell the ears what lies on the bench. Time waits until they know how it sounds, or the first blows would go unheard.
function tune() { if (!ear) return; ear.worker.postMessage({ world: box.value, n: ++ear.n }); ear.tones = []; ear.more = true; drive(); if (hearing) wait(); }
function wait() { const n = ear.n; ear.deaf = true; run(wish); setTimeout(() => { if (n === ear.n) listening(); }, 12e3); }
function listening() { if (ear.deaf) { ear.deaf = false; run(wish); } if (queued) rap(queued); }
// A knock is heard, so time has to run and the sound has to be on. One that comes too early waits.
let taps = [], queued = null;
const soon = () => ear && (ear.deaf || lasing && ear.more);
function rap(p) { queued = null; knock(); if (soon()) queued = p; else { engine.rap(...p); $('#hint').hidden = true; } }
const knock = () => { if (!wish) run(true); if (!hearing) listen(true); };
// ---- laser: one tone of one thing is kept going, or whatever a knock wakes is watched
const size = m => m < 1e-6 ? `${m < 1e-8 ? few.format(m * 1e9) : whole.format(m * 1e9)} nanometres` : `${few.format(m * 1e6)} micrometres`;
let lit = { body: 0, tone: 0, far: .6 }, setFar;
const watched = () => ear?.worker.postMessage({ laser: lasing, quiet: !hearing });
function drive() { ear?.worker.postMessage({ drive: [Math.max(lit.body, 0), Math.max(lit.tone, 0), lasing && lit.tone >= 0 ? lit.far * 1e-6 : 0] }); }
function offer() {
  const s = $('#swing select'), all = ear?.tones ?? []; if (!all[lit.body]?.length) { const i = all.findIndex(t => t.length); if (i >= 0) { lit.body = i; drive(); } }
  const some = all[lit.body] ?? [], key = `${lit.body} ${some.join() || ear?.more}`; if (s.dataset.of !== key) { s.dataset.of = key; s.replaceChildren(make('option', { value: -1, textContent: some.length ? 'whatever a knock wakes' : ear?.more ? 'getting ready' : 'nothing here rings' }), ...some.map((f, i) => make('option', { value: i, textContent: f < 1000 ? `${f} Hz` : `${whole.format(f)} Hz` }))); }
  s.value = lit.tone < some.length ? lit.tone : -1; s.title = now.bodies?.[lit.body]?.name ?? ''; $('#swing label + label').hidden = +s.value < 0;
}
function shine(body, tone, far) { lit = { body: body ?? lit.body, tone: tone ?? lit.tone, far: far ?? lit.far }; if (!lasing) see('laser'); setFar(FAR.at(lit.far), true); drive(); offer(); }
// As loud as it would be where the camera stands.
function level() { const p = hearing && ear ? ear.loud : 0; $('#sound span').textContent = hearing && ear?.deaf ? 'getting ready' : p > 6e-5 ? `${whole.format(20 * Math.log10(p / 2e-5))} dB` : ''; }
const pitches = list => { const some = list.slice(0, 5), k = f => few.format(f / 1000); return some.length ? `${some.map(f => f < 1000 ? `${f} Hz` : `${k(f)} kHz`).join(', ')}${list.length > some.length ? ' and more' : ''}` : 'too high to hear'; };

// ---- controls
const HINTS = { move: 'Drag a thing to carry it, scroll to lift it, let go to drop it. What is fixed slides along the bench, and scrolling turns it.', knock: 'Click a thing to knock on it with a small steel hammer.', ink: 'Click the water to put a drop of ink into it. Hold the button down and the ink keeps running.', press: 'Hold the button down on a thing and a fingertip presses it from above. The colours show where the push goes.' };
function see(what) {
  for (const b of $('#see').children) b.setAttribute('aria-pressed', b.dataset.see === what);
  what === 'heat' ? engine.heat_camera() : what === 'xray' ? engine.xray(kev) : what === 'laser' ? engine.laser() : what === 'air' ? engine.air() : what === 'stress' ? engine.stress() : engine.light();
  const was = lasing; lasing = what === 'laser'; $('#swing').hidden = !lasing; $('[data-tool=look]').textContent = lasing ? 'Vibrometer' : what === 'stress' ? 'Stress gauge' : 'Thermometer'; if (lasing) { ears(); offer(); } if (lasing || was) { drive(); watched(); } cover();
  $('#legend').hidden = what !== 'heat'; $('#kev').hidden = what !== 'xray'; $('#open').hidden = what === 'air' || what === 'stress'; tell();
}
function use(what) { tool = what; for (const b of document.querySelectorAll('[data-tool]')) b.setAttribute('aria-pressed', b.dataset.tool === what); $('#watts').hidden = what !== 'heat'; $('#push').hidden = what !== 'press'; $('#hint').hidden = !HINTS[what]; $('#hint').textContent = HINTS[what] || ''; view.className = what === 'heat' || what === 'ink' || what === 'press' ? 'torch' : ''; if (what === 'press' && !stressed()) see('stress'); if (what === 'ink') { engine.open_ink(); if ($('#see [aria-pressed=true]')?.dataset.see !== 'light') see('light'); } }
function slide(id, value, show, act) { const l = $(id), i = l.querySelector('input'), o = l.querySelector('output'); const set = (x, quiet) => { i.value = x; o.textContent = show(+x); if (!quiet) act(+x); }; i.oninput = () => set(i.value); set(value, true); return set; }
const log = (lo, hi) => ({ of: x => lo * (hi / lo) ** x, at: v => Math.log(v / lo) / Math.log(hi / lo) });
const FAST = log(.01, 100), POWER = log(20, 5000), FORCE = log(1, 5000), KEV = log(20, 500), FAR = log(.02, 5), times = x => `${x < 1 ? few.format(x) : x < 10 ? few.format(Math.round(x * 10) / 10) : whole.format(x)}×`;
let setFast, setCut;
const stressed = () => $('#see [aria-pressed=true]')?.dataset.see === 'stress';
let wish = true;
function run(on) { wish = on; engine.run(on && !(hearing && ear?.deaf)); $('#play').className = on ? '' : 'off'; $('#play').setAttribute('aria-label', on ? 'Stop time' : 'Let time go on'); }
// How much steeper than usual the view is: a button pressed twice does not turn it twice.
function tilt(x) { engine.turn(0, x - leans); leans = x; }
const api = {
  see, use, listen, shine, shut: x => engine.shut(x), fit: () => { engine.fit(); const x = leans; leans = 0; tilt(x); }, tap: list => { taps = list.map((i, k) => [performance.now() + 60 + 700 * k, i]); knock(); $('#hint').hidden = true; }, reset: () => load(scene), speed: x => setFast(FAST.at(x)), cut: x => setCut(x), tilt, again: () => { reread(); run(true); }, rewrite: f => { box.value = f(box.value); reread(); run(true); },
  probe: (body, at) => { engine.probe_at(body, ...at); use('look'); tell(); },
};
function group(g) {
  for (const b of $('#groups').children) b.setAttribute('aria-pressed', b.textContent === g);
  for (const [k, b] of [...$('#scenes').children].entries()) b.hidden = SCENES[k].group !== g;
}
let early = 0;
// What the panel says about a scene.
function head(i) {
  const s = SCENES[i]; for (const [k, b] of [...$('#scenes').children].entries()) b.setAttribute('aria-current', k === i);
  if (s) { group(s.group); const l = $('#scenes'), b = l.children[i]; l.scrollLeft = b.offsetLeft - l.offsetLeft - (l.clientWidth - b.offsetWidth) / 2; }
  $('#title').textContent = s ? s.name : 'Your own bench'; $('#text').replaceChildren(...(s ? s.text : ['Everything here can be changed. Click a thing in the list below, add another, or write the whole bench down in words.']).map(t => make('p', { textContent: t.replace(/ °C/g, '\u00a0°C') })));
}
function load(i, text) {
  // Chosen before the engine was ready: it starts with this one.
  if (!setCut) { early = i; return head(i); }
  scene = i; chosen = -1; const s = SCENES[i]; cutting = 0; setCut(0, true); engine.cut(NaN); engine.go_round(s?.round ?? 0); head(i);
  $('#acts').replaceChildren(...(s ? s.acts : []).map(([t, f]) => make('button', { className: 'act', type: 'button', textContent: t, onclick: () => f(api) })));
  box.value = text ?? s.world; see('light'); setFast(FAST.at(s?.speed ?? 1)); if (!text && s.sound) listen(true); const good = reread(true); run(true); if (!text) { if (s.see) see(s.see); if (s.cut) setCut(s.cut); if (s.laser) { shine(...s.laser); engine.fit(); } leans = 0; tilt(s.tilt ?? 0); if (s.face) engine.turn(-.36, -.34); if (s.aim) engine.aim(...s.aim); if (s.near) engine.zoom(s.near); if (s.sound) use('knock'); else if (s.tool) use(s.tool); else if (['knock', 'ink', 'press'].includes(tool)) use('look'); } return good;
}

// ---- what is on the bench
function choose(i) { chosen = chosen === i ? -1 : i; tell(true); }
function editor() {
  const e = $('#edit'), b = now.bodies[chosen]; e.hidden = !b; if (!b) return e.replaceChildren();
  const p = parts(lines()[b.line]), m = known.find(m => m.id === b.material), start = p.warm < 0 ? C(now.room) : +p.w[p.warm] - (p.w[p.warm + 1] === 'K' ? 273.15 : 0), k = p.w.indexOf('finish');
  const pick = make('select', { onchange: () => put(b.line, q => q.w.splice(q.u + 1, q.many, pick.value)) }, ...known.map(m => make('option', { value: m.id, textContent: m.name, selected: m.id === b.material })));
  const warm = make('input', { type: 'number', min: -70, max: 3700, step: 10, value: Math.round(start), onchange: () => put(b.line, q => { q.warm < 0 ? q.w.splice(q.u + 1 + q.many, 0, warm.value, 'C') : q.w.splice(q.warm, 2, warm.value, 'C'); }) });
  const looks = ['mirror', 'polished', 'satin', 'matte', 'rough'], look = make('select', { onchange: () => put(b.line, q => word(q.w, 'finish', look.value)) }, ...looks.map(x => make('option', { textContent: x, value: x, selected: x === (k < 0 ? 'satin' : p.w[k + 1]) })));
  e.replaceChildren(make('label', { className: 'wide' }, 'Material', pick), make('label', {}, 'Starts at, °C', warm), make('label', {}, 'Finish', look), make('dl'),
    make('p', { className: 'row' }, make('button', { className: 'act quiet', type: 'button', textContent: 'Take it away', onclick: () => { const l = lines(); l.splice(b.line, 1); box.value = l.join('\n'); chosen = -1; reread(); } })));
  if (!m.known) e.append(make('p', { className: 'wide', style: 'grid-column:1/-1;margin:0;color:var(--dim)', textContent: `This collection has no complete heat data for ${m.name.toLowerCase()}, so it keeps its temperature.` }));
}
function facts() {
  const b = now.bodies[chosen], dl = $('#edit dl'); if (!b || !dl) return;
  const rows = [['Coldest place', degrees(b.least)], ['Hottest place', degrees(b.most)]];
  // Only what counts: at least a hundredth of the largest.
  const most = Math.max(.005, ...[b.basks, ...b.gives].map(g => Math.abs(g) / 100));
  if (b.basks > .0005) rows.push(['Takes from the sunlight', b.basks < .1 ? `${few.format(b.basks * 1000)} mW` : `${few.format(b.basks)} W`]);
  ['by radiation', 'to the air', 'by touch', 'by boiling away'].forEach((how, i) => { const g = b.gives[i]; if (Math.abs(g) > most) rows.push([`${g < 0 ? 'Gains' : 'Loses'} ${how.replace('to the air', g < 0 ? 'from the air' : 'to the air')}`, `${few.format(Math.abs(g))} W`]); });
  if (b.left < 1) rows.push(['Left of it', b.left ? `${few.format(b.left * 100)} %` : 'nothing, it has melted away']); else if (b.liquid > .0005) rows.push(['Molten', `${whole.format(b.liquid * 100)} %`]);
  if (b.pulled != null) rows.push(['Pulled by, where it is worst', force(b.pulled)], [`${ends(b)} at about`, `${whole.format(b.breaks)} MPa`]);
  rows.push(['Weighs', b.grams < 1000 ? `${few.format(b.grams)} g` : `${few.format(b.grams / 1000)} kg`]);
  if (b.tug > 1e-5) rows.push(['Magnets pull or push with', b.tug < .01 ? `${few.format(b.tug * 1000)} mN` : `${few.format(b.tug)} N`]);
  rows.push(b.fixed ? ['Moves', 'held in place'] : b.rests ? ['Moves', 'at rest'] : ['Moves', `${b.speed < .001 ? 0 : few.format(b.speed)} m/s, turns ${few.format(Math.round(b.spins * 100) / 100)}× a second`]);
  if (ear && !(ear.more && !ear.tones[chosen]?.length)) rows.push(['Rings at', pitches(ear.tones[chosen] || [])]);
  if (b.blow && b.blow.speed > .05) rows.push([`Hardest blow, on ${b.blow.on ? `the ${b.blow.on.toLowerCase()}` : 'the bench'}`, `${few.format(b.blow.speed)} m/s, ${whole.format(b.blow.back * 100)} % came back`]);
  dl.replaceChildren(...rows.flatMap(([a, c]) => [make('dt', { textContent: a }), make('dd', { textContent: c })]));
}
function glow(k) { const t = Math.min(1, Math.max(0, (C(k) - 480) / 900)); return k < 750 ? '#6b6f73' : `hsl(${8 + 40 * t} 100% ${34 + 34 * t}%)`; }
function tell(all = false) {
  now = JSON.parse(engine.status()); const list = $('#bodies');
  if (all || list.children.length !== now.bodies.length) { list.replaceChildren(...now.bodies.map((b, i) => make('button', { type: 'button', onclick: () => choose(i) }, make('i'), make('span', { textContent: b.name }), make('em')))); if (!now.bodies.length) list.append(make('p', { textContent: 'Nothing yet.' })); editor(); }
  // Where many of the same lie side by side, one line stands for all of them.
  const same = i => now.bodies[i]?.name, first = i => i < 1 || same(i - 1) !== same(i);
  now.bodies.forEach((b, i) => { const r = list.children[i]; if (first(i)) { let n = 1; while (same(i + n) === b.name) n++; for (let k = 0; k < n; k++) list.children[i + k].hidden = n > 4 && k > 0 && i + k !== chosen; r.children[1].textContent = n > 4 ? `${b.name} × ${n}` : b.name; } r.setAttribute('aria-pressed', i === chosen); r.children[0].style.background = glow(b.most); r.children[2].textContent = !b.left ? 'melted away' : Math.abs(b.most - b.least) > 8 ? `${whole.format(C(b.least))} to ${degrees(b.most)}` : degrees(b.mean); });
  const ink = $('[data-tool=ink]'), wet = now.bodies.some(b => b.material === 'water' || b.material === 'ice'); if (ink.hidden === wet) { ink.hidden = !wet; if (!wet && tool === 'ink') use('look'); cover(); }
  const push = $('[data-tool=press]'), clear = now.bodies.some(b => b.breaks); if (push.hidden === clear) { push.hidden = !clear; if (!clear && tool === 'press') use('look'); cover(); }
  pull();
  facts(); level();
  const slow = now.running && now.speed > now.pace * 1.15 && now.time > 1 && now.pace > 0;
  $('#clock').textContent = clock(now.time); $('#fast output').textContent = slow && now.boxes ? `${times(now.pace)} of ${times(speed)}` : times(speed); $('#legend').children[1].textContent = degrees(now.scale[0]); $('#legend').children[2].textContent = degrees(now.scale[1]);
  pin();
}
// How hard the one that is worst off is pulled, and what it would bear.
const force = v => `${few.format(Math.abs(v) < .01 ? Math.round(v * 1e3) / 1e3 || 0 : v)} MPa`;
const ends = b => b.material === 'polycarbonate' ? 'Gives way' : 'Breaks';
function pull() {
  const e = $('#pull'); e.hidden = now.band !== 'stress' || !$('#hint').hidden; if (e.hidden) return;
  const some = now.bodies.filter(b => b.pulled != null), worst = some.reduce((a, b) => !a || b.pulled / b.breaks > a.pulled / a.breaks ? b : a, null);
  const text = !some.length ? (now.bodies.some(b => b.breaks) ? 'The walls here are too thin for the boxes in which stress is worked out.' : 'Stress shows in glass, silica glass and polycarbonate. Nothing here is made of them.')
    : innerWidth < 600 ? `Worst pull ${force(worst.pulled)}. ${worst.pulled > worst.breaks ? `A real one ${ends(worst).toLowerCase()}` : ends(worst)} at about ${whole.format(worst.breaks)}.`
    : worst.pulled < .001 ? `${worst.name}: hardly pulled anywhere. It ${ends(worst).toLowerCase()} at about ${whole.format(worst.breaks)} MPa.`
    : worst.pulled > worst.breaks ? `${worst.name}: pulled by ${force(worst.pulled)} where it is worst. A real one would have ${worst.material === 'polycarbonate' ? 'given way' : 'cracked'} at about ${whole.format(worst.breaks)}.`
    : `${worst.name}: pulled by ${force(worst.pulled)} where it is worst. It ${ends(worst).toLowerCase()} at about ${whole.format(worst.breaks)}.`;
  if (e.textContent !== text) e.textContent = text;
}
const clock = s => s < 60 ? `${s.toFixed(1)} s` : s < 3600 ? `${Math.floor(s / 60)} min ${Math.floor(s % 60)} s` : `${(s / 3600).toFixed(1)} h`;
// Above the place, or below it where the controls are in the way; and never beyond the edge of the picture.
function pin() {
  label(); const e = $('#pin'); if (e.hidden) return;
  const top = ($('#legend').hidden ? $(lasing ? '#swing' : '#see') : $('#legend')).getBoundingClientRect().bottom - view.getBoundingClientRect().top;
  const note = e.lastElementChild, x = now.probe.x * view.clientWidth, wide = note.offsetWidth, room = view.clientWidth - wide - 8;
  e.classList.toggle('low', now.probe.y * view.clientHeight < top + note.offsetHeight + 20);
  note.style.left = `${Math.max(8, Math.min(room, x + 16 > room ? x - 16 - wide : x + 16)) - x}px`;
}
function label() {
  const p = now.probe, e = $('#pin'); e.hidden = !p || p.x == null; if (e.hidden) return; const w = view.clientWidth, h = view.clientHeight;
  e.style.transform = `translate(${p.x * w}px,${p.y * h}px)`; e.style.opacity = p.free ? 1 : .35; e.querySelector('b').textContent = degrees(p.kelvin);
  if (now.band === 'laser') { e.querySelector('b').textContent = p.swings > 1e-10 ? size(p.swings) : 'Still'; e.querySelector('span').textContent = p.swings > 1e-10 ? `${p.name}. So far this place swings to each side.` : `${p.name}. This place does not swing.`; return; }
  if (now.band === 'stress') {
    const [most, least] = p.stress ?? []; e.querySelector('b').textContent = !p.stress ? degrees(p.kelvin) : most > -least ? `Pulled by ${force(most)}` : `Pushed by ${force(-least)}`;
    e.querySelector('span').textContent = !p.stress ? `${p.name}. ${p.clear ? 'Its walls are too thin to work out its stress.' : 'Stress is worked out for clear things only.'}`
      : `${p.name}. ${most > 0 && least < 0 ? `In one direction it is pulled by ${force(most)}, in another pushed by ${force(-least)}.` : most > 0 ? `It is pulled in every direction, least by ${force(least)}.` : `It is pushed from every direction, least by ${force(-most)}.`}`; return;
  }
  const film = p.oxide > 0 && (p.oxide < 1000 ? `${p.oxide < 10 ? few.format(p.oxide) : whole.format(p.oxide)} nanometres` : `${few.format(p.oxide / 1000)} micrometres`);
  const bits = [`${p.skin ? `${p.material} under ${p.skin.toLowerCase()}` : p.flakes ? `${p.material} with flakes of nickel in a film` : film ? `${p.material} under ${film} of oxide` : p.material}${p.phase && p.phase.toLowerCase() !== p.material.toLowerCase() ? `, ${p.phase}` : ''}.`];
  if (now.band === 'heat') bits.push(Math.abs(p.apparent - p.kelvin) > 3 ? `It sends out only ${whole.format(p.glows * 100)} % of what something black would. A heat camera takes it for ${degrees(p.apparent)}.` : 'The heat camera is nearly right here.');
  else if (p.magnet) bits.push(p.magnet.tesla > 0 ? `Magnetised to ${few.format(p.magnet.tesla)} tesla.${p.magnet.lost > .004 ? ` Heat has taken ${whole.format(p.magnet.lost * 100)} % of its strength for good.` : ` At ${degrees(p.magnet.ends)} nothing would be left.`}` : 'Too hot: no longer a magnet, and it will not be one again.');
  else if (p.iron) bits.push(p.kelvin >= p.iron.ends ? `Above ${degrees(p.iron.ends)} it is not magnetic.` : `The magnets have lined up ${p.iron.share < .01 ? 'less than 1' : whole.format(p.iron.share * 100)} % of its atoms' own magnetism.`);
  else if (p.tesla != null) bits.push(`The magnetic field here is ${p.tesla < 1e-3 ? `${few.format(p.tesla * 1e6)} microtesla` : p.tesla < 1 ? `${few.format(p.tesla * 1e3)} millitesla` : `${few.format(p.tesla)} tesla`}${p.tesla > 5e-5 ? `, ${whole.format(p.tesla / 5e-5)} times that of the Earth` : ''}.`);
  else if (p.conductivity) bits.push(`Conducts ${few.format(p.conductivity)} W/m/K, stores ${whole.format(p.capacity)} J/kg/K.`);
  e.querySelector('span').textContent = bits.join(' ');
}

// ---- pointer
// Writes down that something was turned. Turns count one after the other, so only the last one can take it in.
function spin(w, by) { if (Math.abs(by) < .05) return; const k = w.lastIndexOf('turn'), last = k > 0 && !/^[xyz]$/.test(w[k + 2]) && w.lastIndexOf('stand') < k, to = Math.round(10 * ((last ? +w[k + 1] : 0) + by)) / 10; if (last) w[k + 1] = String(to); else w.push('turn', String(to)); }
const fingers = new Map(); let held = null, travelled = 0, gap = 0, carrying = null, pours = null;
// How much dye is in the ink, in milligrams in a litre, and how wide a drop of it is, in metres: the first one and those that follow.
const INK = 600, DROP = .005, STREAM = .003;
const place = e => { const r = view.getBoundingClientRect(); return [(e.clientX - r.left) / r.width, (e.clientY - r.top) / r.height]; };
view.onpointerdown = e => {
  view.setPointerCapture(e.pointerId); const p = place(e); fingers.set(e.pointerId, p); if (held === 'move') return; travelled = 0; if (fingers.size > 1) { if (held === 'heat') engine.torch(0, 0, 0); if (held === 'press') engine.press(0, 0, 0); pours = null; held = 'two'; gap = 0; return; }
  carrying = e.pointerId; held = e.button === 2 || e.button === 1 || e.shiftKey ? 'shift' : tool === 'move' && engine.grab(...p) ? 'move' : tool === 'heat' && engine.torch(...p, watts) ? 'heat' : tool === 'press' && engine.press(...p, newtons) ? 'press' : tool === 'ink' && !lasing && engine.ink(...p, DROP, INK) ? 'ink' : 'turn';
  if (held === 'press') { $('#hint').hidden = true; if (!wish) run(true); }
  if (held === 'ink') pours = { p, from: performance.now() + 250 };
};
view.onpointermove = e => {
  const p = place(e), was = fingers.get(e.pointerId); if (!was) { if (e.pointerType === 'mouse' && tool !== 'heat') view.classList.toggle('point', engine.over(...p) >= 0); return; }
  const dx = p[0] - was[0], dy = p[1] - was[1], wide = view.clientWidth / view.clientHeight; travelled += Math.hypot(dx * view.clientWidth, dy * view.clientHeight); fingers.set(e.pointerId, p);
  if (held === 'two') { const [a, b] = [...fingers.values()]; if (!b) return; const g = Math.hypot((a[0] - b[0]) * wide, a[1] - b[1]); if (gap) engine.zoom(gap / g); gap = g; engine.shift(dx / 2, dy / 2 / wide); }
  else if (held === 'turn') engine.turn(dx * 4.5, dy * 3); else if (held === 'shift') engine.shift(dx, dy / wide); else if (held === 'move') { if (e.pointerId === carrying) engine.drag(...p); else engine.lift(-.2 * dy); } else if (held === 'heat') engine.torch(...p, watts); else if (held === 'press') engine.press(...p, newtons); else if (held === 'ink' && travelled > 4) pours = { p, from: 0, last: pours?.last ?? pours?.p };
};
const up = e => {
  if (!fingers.delete(e.pointerId) || held === 'move' && e.pointerId !== carrying) return; const p = place(e);
  if (held === 'heat') engine.torch(0, 0, 0);
  if (held === 'press') engine.press(0, 0, 0);
  pours = null; let spun = false;
  if (held === 'move') { $('#hint').hidden = true; const i = engine.drop_it(); if (i >= 0) { const b = JSON.parse(engine.status()).bodies[i], l = lines(), q = parts(l[b.line]), k = q.w.indexOf('at'), xy = b.at.map(v => String(Math.round(v * 10) / 10)); if (k < 0) q.w.push('at', ...xy); else q.w.splice(k + 1, 2, ...xy); spin(q.w, engine.spun()); spun = Math.abs(engine.spun()) > .05; l[b.line] = q.w.join(' '); box.value = l.join('\n'); } }
  if (travelled < 5 && !spun && held !== 'two' && held !== 'ink' && held !== 'press' && e.type === 'pointerup') { if (lasing) { const i = engine.over(...p); if (i >= 0 && i !== lit.body && ear?.tones[i]?.length) shine(i, Math.min(lit.tone, 0)); } if (tool === 'knock') rap(p); else if (!engine.touch(...p)) $('#pin').hidden = true; tell(); }
  held = fingers.size ? 'two' : null; gap = 0;
};
view.onpointerup = up; view.onpointercancel = up; view.oncontextmenu = e => e.preventDefault();
view.addEventListener('wheel', e => { e.preventDefault(); const d = e.deltaY * (e.deltaMode ? 30 : 1); if (held !== 'move' || !engine.lift(-1e-4 * d)) engine.zoom(Math.exp(.0016 * d)); }, { passive: false });
view.onkeydown = e => {
  const k = { ArrowLeft: () => engine.turn(-.1, 0), ArrowRight: () => engine.turn(.1, 0), ArrowUp: () => engine.turn(0, .06), ArrowDown: () => engine.turn(0, -.06), '+': () => engine.zoom(.9), '=': () => engine.zoom(.9), '-': () => engine.zoom(1.1), ' ': () => run(!now.running), 1: () => see('light'), 2: () => see('heat'), 3: () => see('xray'), 4: () => see('laser'), 5: () => see('air'), 6: () => see('stress') }[e.key];
  if (k && !e.metaKey && !e.ctrlKey) { e.preventDefault(); k(); }
};

// ---- start
function measure() { const k = Math.min(devicePixelRatio || 1, 2), w = Math.max(1, Math.round(view.clientWidth * k)), h = Math.max(1, Math.round(view.clientHeight * k)); if (w !== view.width || h !== view.height) { view.width = w; view.height = h; engine?.size(w, h); cover(); } }
// How much of the picture lies under the controls. The laser's have a second row once it is known what rings.
function cover() { const v = view.getBoundingClientRect(), t = $('#tools').getBoundingClientRect(), s = $(lasing ? '#swing' : '#see').getBoundingClientRect(), more = lasing && $('#swing label + label').hidden ? 40 : stressed() ? (innerWidth < 600 ? 46 : 62) : 0; engine?.cover((v.bottom - t.top) / v.height, (s.bottom + more - v.top) / v.height); }
function sources() {
  const all = new Map(); for (const m of known) for (const [what, list] of Object.entries(m.sources)) for (const s of list) { const k = all.get(s) || new Set(); k.add(m.name); all.set(s, k); }
  $('#sources').replaceChildren(make('p', {}, make('b', { textContent: 'Measurements from' })), make('ul', {}, ...[...all].map(([s, m]) => make('li', { textContent: `${s} (${m.size > 6 ? `${m.size} materials` : [...m].join(', ')})` }))));
}
// Every law on the bench is a program that has to be translated for this graphics card first, and wgpu has that done one after
// the other. Here the browser does all of them at the same time, in the background; until then wgpu holds something to stand in.
const made = { all: [], done: 0 };
function together() {
  for (const kind of ['Compute', 'Render']) {
    const name = `create${kind}Pipeline`, device = GPUDevice.prototype, pass = globalThis[`GPU${kind}PassEncoder`].prototype;
    const make = device[name], later = device[`${name}Async`], set = pass.setPipeline;
    device[name] = function (d) {
      const p = { real: null, now: () => make.call(this, d), getBindGroupLayout: i => p.real.getBindGroupLayout(i) };
      // What cannot be translated is asked for once more in the plain way, so that the error is heard.
      const there = later.call(this, d).catch(p.now).then(r => { p.real = r; }), wait = () => { p.wait = null; made.all.push(there.then(() => { made.done += 1; })); };
      // Nobody waits for one that may be needed later, until it is.
      if (d.label?.startsWith('spare ')) p.wait = wait; else wait();
      return p;
    };
    pass.setPipeline = function (p) {
      delete this.dispatchWorkgroups;
      // It is needed before it is there. This picture goes without, and the page waits before the next one: to have it translated
      // at once would stop the whole page for seconds.
      if (p.wait && !p.real) { p.wait(); this.dispatchWorkgroups = () => {}; } else set.call(this, p.now ? p.real ??= p.now() : p);
    };
  }
}
async function translated() {
  const told = setInterval(() => say([`Getting your graphics card ready: ${made.done} of ${made.all.length}`, 'The first visit takes longest.']), 250);
  await Promise.all(made.all); clearInterval(told);
}
async function start() {
  if (!navigator.gpu) return say(['This page computes on your graphics card through WebGPU, which this browser does not offer.', 'It works in current versions of Chrome, Edge and Safari.']);
  measure(); await init(); known = JSON.parse(materials()); sources(); $('#known').textContent = `Materials: ${known.map(m => m.id).join(', ')}.`;
  $('#scenes').append(...SCENES.map((s, i) => make('button', { type: 'button', textContent: s.name, onclick: () => load(i) })));
  $('#groups').append(...new Set(SCENES.map(s => s.group)).values().map(g => make('button', { type: 'button', textContent: g, onclick: () => load(SCENES.findIndex(s => s.group === g)) })));
  $('#add>div').append(...THINGS.map(([n, t]) => make('button', { className: 'act quiet', type: 'button', textContent: n, onclick: () => {
    if (!setCut) return;
    // The first free place, going round the middle.
    const old = box.value.trimEnd(); for (let k = 0; k < 40; k++) { const r = k ? 8 + 3.4 * k : 0, a = 2.4 * k; box.value = `${old}\n${t} at ${Math.round(r * Math.cos(a))} ${Math.round(r * Math.sin(a) * .7)}`; try { engine.read(box.value); } catch (e) { break; } if (!engine.crowded()) break; } reread(true); } })));
  let text = null; try { text = location.hash.length > 1 ? decodeURIComponent(location.hash.slice(1)) : null; } catch { /* a broken link starts the first bench */ }
  head(text ? -1 : early); together(); engine = await Engine.open(view, SCENES[0].world, translated);
  setFast = slide('#fast', FAST.at(1), x => times(speed = FAST.of(x)), x => engine.speed(FAST.of(x))); setCut = slide('#open', 0, x => x ? '' : 'off', x => { cutting = x; engine.cut(x ? 1 - 2 * x : NaN); });
  slide('#watts', POWER.at(watts), x => `${few.format(watts = POWER.of(x))} W`, () => {}); slide('#push', FORCE.at(newtons), x => `${few.format(newtons = FORCE.of(x))} N`, () => {}); slide('#kev', KEV.at(kev), x => `${whole.format(kev = KEV.of(x))} keV`, () => engine.xray(kev));
  setFar = slide('#swing', FAR.at(lit.far), x => size(1e-6 * (lit.far = FAR.of(x))), drive); $('#swing select').onchange = e => shine(lit.body, +e.target.value);
  for (const b of $('#see').children) b.onclick = () => see(b.dataset.see); for (const b of document.querySelectorAll('[data-tool]')) b.onclick = () => use(b.dataset.tool);
  $('#play').onclick = () => run(!wish); $('#sound').onclick = () => listen(!hearing); $('#again').onclick = () => api.again(); $('#reread').onclick = () => reread(true);
  $('#share').onclick = async () => { const u = `${location.origin}${location.pathname}#${encodeURIComponent(box.value)}`; history.replaceState(null, '', u); try { await navigator.clipboard.writeText(u); $('#share').textContent = 'Copied'; } catch { $('#share').textContent = 'It is in the address bar'; } setTimeout(() => { $('#share').textContent = 'Copy a link to it'; }, 2000); };
  new ResizeObserver(measure).observe(view); cover(); if (matchMedia('(pointer: coarse)').matches) HINTS.move = HINTS.move.replace('scroll to lift it', 'slide a second finger up to lift it');
  if (text) load(-1, text); else load(early);
  let last = 0, drawn = 0, waits = 0, said = false;
  const beat = t => {
    // A bench may need a law that no bench before it did.
    if (made.done < made.all.length) { for (const x of taps) x[0] += 17; waits ||= t; if (!said && t - waits > 400) { said = true; say(['Getting your graphics card ready for this bench', 'The first visit takes longest.']); $('#load').classList.add('over'); $('#load').classList.remove('gone'); } if (said) drawn = 0; return requestAnimationFrame(frame); }
    waits = 0; said = false; if (soon()) for (const x of taps) x[0] += 17; while (taps[0]?.[0] < t) engine.tap(taps.shift()[1]); if (pours && pours.from < t) { const a = pours.last ?? pours.p, b = pours.p; for (const k of a[0] === b[0] && a[1] === b[1] ? [1] : [1 / 3, 2 / 3, 1]) engine.ink(a[0] + k * (b[0] - a[0]), a[1] + k * (b[1] - a[1]), STREAM, INK); pours.last = b; } if (engine.frame()) drawn += 1; if ((hearing || lasing) && ear) { const n = engine.news(); ear.worker.postMessage({ news: n }, [n.buffer]); } if (t - last > 120) { last = t; tell(); const bad = engine.trouble(); if (bad) { console.error(bad); $('#trouble').hidden = false; } if (drawn > 8) $('#load').classList.add('gone'); } requestAnimationFrame(frame);
  };
  // A fault in the engine's own program ends it. Without a word the picture would only stand still.
  const frame = t => { try { beat(t); } catch (e) { console.error(e); say(['The bench has stopped. That is a fault in its program, not something you did.']); $('#load').append(make('button', { type: 'button', textContent: 'Load it again', onclick: () => location.reload() })); $('#load').classList.remove('gone'); } };
  requestAnimationFrame(frame); globalThis.bench = { engine, api, load, status: () => now, ear: () => ear };
}
start().catch(async e => {
  console.error(e);
  // Some browsers name WebGPU and then have no card for it.
  const card = await navigator.gpu?.requestAdapter().catch(() => null);
  say(card ? ['The engine could not start.', String(e.message || e)] : ['This page computes on your graphics card through WebGPU, but this browser gives it no graphics card.', 'Hardware acceleration may be switched off in its settings. The page works in current versions of Chrome, Edge and Safari.']);
});
