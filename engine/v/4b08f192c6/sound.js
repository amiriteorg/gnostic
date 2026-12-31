// The ears of the bench, on a thread of their own: what is told of the bench goes in, sound comes out.
import init, { Listener } from './gnostic_bench.js';
let ears = null, rate = 48000, busy = false, n = 0;
// For the laser: whether nobody listens, so that time has to be kept here, and which shapes the bench knows already.
let quiet = true, timer = 0, last = 0; const sent = new Set();
const ready = init();
// Work that has to be done once is cut into pieces of a few milliseconds, so that the sound never has to wait for long. A
// browser makes every timer wait at least four of them, hence the bundles.
function later() { if (!busy) { busy = true; setTimeout(work); } }
function work() { busy = false; const end = performance.now() + 12; let more = !!ears; while (more && performance.now() < end) more = ears.work(); postMessage({ tones: ears?.tones() ?? '[]', more, n }); if (more) later(); }
function watch() {
  const t = performance.now(), gone = Math.min((t - last) / 1e3, .1); last = t; if (!ears) return;
  if (quiet) ears.play(Math.round(rate * gone));
  const w = ears.swings();
  for (let i = 0; i < w.length; i += 6) { const k = `${w[i]}:${w[i + 1]}`; if (!sent.has(k)) { const shape = ears.shape(w[i], w[i + 1]); sent.add(k); postMessage({ n, shape, body: w[i], tone: w[i + 1] }, [shape.buffer]); } }
  postMessage({ n, swings: w });
}
onmessage = async ({ data: d }) => {
  await ready;
  if (d.rate) { rate = d.rate; ears?.rate(rate); }
  if (d.laser != null) { quiet = d.quiet; clearInterval(timer); last = performance.now(); timer = d.laser ? setInterval(watch, 33) : 0; }
  if (d.speaker) d.speaker.onmessage = ({ data: some }) => { const s = ears ? ears.play(some) : new Float32Array(2 * some); d.speaker.postMessage(s, [s.buffer]); };
  // The bench itself says what is wrong with a description.
  if (d.world != null) { n = d.n; sent.clear(); try { if (ears) ears.again(d.world); else ears = new Listener(d.world, rate); } catch { /* it keeps the old one */ } later(); }
  if (d.drive && ears) ears.drive(...d.drive);
  if (d.news && ears) { ears.hear(d.news); postMessage({ loud: ears.loud() }); }
};
