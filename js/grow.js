// Builds every surface of the neuron scene. It runs in a worker, so that the scene on screen keeps moving, or here where a worker cannot start.
import { rng } from './gl.js'; import { stretches, skin, spines, stump } from './skin.js'; import { crowd } from './crowd.js';
const BODY = [[0, 0, 0, 7], [.3, 5.2, 0, 5.2], [-.2, -2.6, .4, 6.3]];
export async function grow(d, path, rest) { const list = stretches(d, path, rng(4)); return { full: await skin(list, BODY, path, rest), light: await skin(list, BODY, path, rest, true), spines: spines(list, path), near: await stump(false), far: await stump(true), crowd: crowd() }; }
const parts = o => Object.values(o).flatMap(v => ArrayBuffer.isView(v) ? [v.buffer] : typeof v === 'object' ? parts(v) : []);
export const inWorker = (d, path, rest) => new Promise(done => { let w; const plain = () => { w?.terminate(); done(grow(d, path, rest)); }; try { w = new Worker(new URL('./grow.js', import.meta.url), { type: 'module' }); w.onmessage = e => { w.terminate(); done(e.data); }; w.onerror = plain; w.postMessage({ d, path }); } catch { plain(); } });
if (typeof WorkerGlobalScope !== 'undefined') onmessage = async e => { const o = await grow(e.data.d, e.data.path); postMessage(o, parts(o)); };
