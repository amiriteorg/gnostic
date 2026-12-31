// Data files are lossless pictures whose red, green and blue bytes are the numbers. They are read here without a canvas, because some
// browsers add noise to what a canvas gives back, and in a worker, so that the scene on screen keeps moving.
export async function pixels(blob) {
  const b = new Uint8Array(await blob.arrayBuffer()), v = new DataView(b.buffer), parts = []; let w = 0, h = 0;
  for (let i = 8; i < b.length;) { const n = v.getUint32(i), kind = String.fromCharCode(...b.subarray(i + 4, i + 8)); if (kind === 'IHDR') { w = v.getUint32(i + 8); h = v.getUint32(i + 12); if (b[i + 16] !== 8 || b[i + 17] !== 2 || b[i + 20]) throw new Error('not a plain colour picture'); } if (kind === 'IDAT') parts.push(b.subarray(i + 8, i + 8 + n)); i += n + 12; }
  const raw = new Uint8Array(await new Response(new Blob(parts).stream().pipeThrough(new DecompressionStream('deflate'))).arrayBuffer()), row = w * 3, out = new Uint8Array(row * h);
  for (let y = 0; y < h; y++) { // each row was stored as differences from its neighbours, in one of five ways
    const o = y * row, s = y * (row + 1) + 1, how = raw[s - 1], up = o - row;
    if (how === 0) out.set(raw.subarray(s, s + row), o);
    else if (how === 1) for (let x = 0; x < row; x++) out[o + x] = raw[s + x] + (x < 3 ? 0 : out[o + x - 3]);
    else if (how === 2) for (let x = 0; x < row; x++) out[o + x] = raw[s + x] + (y ? out[up + x] : 0);
    else if (how === 3) for (let x = 0; x < row; x++) out[o + x] = raw[s + x] + ((x < 3 ? 0 : out[o + x - 3]) + (y ? out[up + x] : 0) >> 1);
    else for (let x = 0; x < row; x++) { const a = x < 3 ? 0 : out[o + x - 3], c = y ? out[up + x] : 0, d = x < 3 || !y ? 0 : out[up + x - 3], p = a + c - d, i = Math.abs(p - a), j = Math.abs(p - c), k = Math.abs(p - d); out[o + x] = raw[s + x] + (i <= j && i <= k ? a : j <= k ? c : d); }
  }
  return out;
}
if (typeof WorkerGlobalScope !== 'undefined') onmessage = async e => { try { const o = await pixels(e.data); postMessage(o, [o.buffer]); } catch { postMessage(null); } };
