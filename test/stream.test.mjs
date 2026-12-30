// The flow past a rod against measurements and published calculations. Small grids, so the limits are a few per cent wide; the scene itself uses 20 cells across the rod.
import test from 'node:test'; import assert from 'node:assert/strict';
import { Stream, units, reach, speed, W, CX, CY, OPP } from '../js/stream.js';
const near = (a, b, tol, what) => assert.ok(Math.abs(a - b) <= tol, `${what}: got ${a}, expected ${b} within ${tol}`);
// lets the stream run for so many rod widths and gives back what the rod feels from the moment `from` on
function run({ n = 10, re, turns, from, spin = 0, wide = 12, long = 15, ahead = 5, fastest = .2, kick = .5 }) {
  const s = new Stream(n, wide, long, ahead, fastest).start(re), T = n / s.u0, lift = [], drag = [];
  for (let k = 0; k < turns * T; k++) { s.spin = (spin || (k < 4 * T ? kick * Math.sin(Math.PI * k / 4 / T) : 0)) * s.u0 / s.r; s.step(); if (k > from * T) { lift.push(s.lift); drag.push(s.drag); } }
  const mean = a => a.reduce((x, y) => x + y, 0) / a.length, m = mean(lift), up = []; for (let i = 1; i < lift.length; i++) if (lift[i - 1] < m && lift[i] >= m) up.push(i - (lift[i] - m) / (lift[i] - lift[i - 1]));
  return { s, drag: mean(drag), lift: m, sway: (Math.max(...lift) - Math.min(...lift)) / 2, pace: up.length > 1 ? T * (up.length - 1) / (up.at(-1) - up[0]) : 0 };
}
test('stream: the nine directions carry mass, speed and friction as they must', () => {
  const sum = f => W.reduce((a, w, i) => a + w * f(i), 0); near(sum(() => 1), 1, 1e-15, 'weights'); near(sum(i => CX[i] ** 2), 1 / 3, 1e-15, 'xx'); near(sum(i => CX[i] * CY[i]), 0, 1e-15, 'xy'); near(sum(i => CX[i] ** 2 * CY[i] ** 2), 1 / 9, 1e-15, 'xxyy');
  OPP.forEach((j, i) => assert.ok(CX[j] === -CX[i] || !CX[i] && !CX[j], 'opposites')); near(reach(6, 0, -1, 0, 5.4), .6, 1e-12, 'distance to the wall'); const q = units(20); near(q.nu * q.dx ** 2 / q.dt, 1.004e-6, 1e-15, 'water is as sticky as water'); near(speed(100), .01434, 1e-5, 'stream in m/s');
});
test('stream: at Reynolds number 100 the wake swings about once in six rod widths', () => {
  const r = run({ re: 100, turns: 52, from: 34 }); near(r.pace, .171, .009, 'swings for each rod width (0.165 in open water, more between walls)'); near(r.drag, 1.5, .12, 'drag'); near(r.sway, .36, .08, 'sideways push'); near(r.lift, 0, .03, 'the two sides are alike');
});
test('stream: at Reynolds number 20 two still whirls sit behind the rod and nothing swings', () => {
  const { s, sway } = run({ re: 20, turns: 15, from: 13, long: 10, ahead: 4, fastest: .4, kick: 0 }), at = x => (s.ux[Math.floor(s.cy) * s.l + x] + s.ux[Math.ceil(s.cy) * s.l + x]) / 2; let x = Math.ceil(s.cx + s.r) + 1; while (at(x) < 0) x++;
  near((x - at(x) / (at(x) - at(x - 1)) - s.cx - s.r) / s.n, .97, .09, 'length of the still water in rod widths (published 0.92 to 0.94; the scene’s own grid gives 0.94, this coarse one about 1)'); assert.ok(sway < .02, `sway ${sway}`);
});
test('stream: a rod turning 2.2 times as fast as the stream is pushed hard to one side and stops the swinging', () => {
  const still = run({ re: 100, turns: 22, from: 15, spin: 2.2, long: 13, ahead: 5 }); assert.ok(Math.abs(still.lift) > 4.5 && Math.abs(still.lift) < 7.5, `push ${still.lift}`); assert.ok(still.drag < 1, `drag ${still.drag}`); assert.ok(still.sway < .3 * Math.abs(still.lift), `sway ${still.sway}`);
});
