// The ears of the bench, on a thread of their own: what is told of the bench goes in, sound comes out.
import init, { Listener } from './gnostic_bench.js';
let ears = null, rate = 48000, busy = false, n = 0;
const ready = init();
// Work that has to be done once is cut into pieces of a few milliseconds, so that the sound never has to wait for long. A
// browser makes every timer wait at least four of them, hence the bundles.
function later() { if (!busy) { busy = true; setTimeout(work); } }
function work() { busy = false; const end = performance.now() + 12; let more = !!ears; while (more && performance.now() < end) more = ears.work(); postMessage({ tones: ears?.tones() ?? '[]', more, n }); if (more) later(); }
onmessage = async ({ data: d }) => {
  await ready;
  if (d.rate) rate = d.rate;
  if (d.speaker) d.speaker.onmessage = ({ data: some }) => { const s = ears ? ears.play(some) : new Float32Array(2 * some); d.speaker.postMessage(s, [s.buffer]); };
  // The bench itself says what is wrong with a description.
  if (d.world != null) { n = d.n; try { if (ears) ears.again(d.world); else ears = new Listener(d.world, rate); } catch { /* it keeps the old one */ } later(); }
  if (d.news && ears) { ears.hear(d.news); postMessage({ loud: ears.loud() }); }
};
