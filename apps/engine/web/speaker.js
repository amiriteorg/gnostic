// Plays what the ears hear and asks for more in good time. One Pa, 94 dB, is a quarter of the full range; the
// first moment of a hard blow is louder than that leaves room for and is bent into it, as no small speaker could follow.
registerProcessor('speaker', class extends AudioWorkletProcessor {
  constructor() {
    super(); this.row = []; this.at = 0; this.left = 0; this.asked = 0;
    this.port.onmessage = ({ data }) => { this.ears = data; data.onmessage = ({ data: s }) => { this.row.push(s); this.left += s.length / 2; this.asked -= s.length / 2; }; };
  }
  process(_, [out]) {
    const [l, r] = out;
    for (let i = 0; i < l.length && this.row.length; i++) {
      const s = this.row[0]; l[i] = Math.tanh(.25 * s[this.at]); (r ?? l)[i] = Math.tanh(.25 * s[this.at + 1]);
      this.at += 2; this.left -= 1; if (this.at >= s.length) { this.row.shift(); this.at = 0; }
    }
    if (this.ears) while (this.left + this.asked < 1400) { this.ears.postMessage(256); this.asked += 256; }
    return true;
  }
});
