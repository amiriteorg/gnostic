// Lets the patch of Saturn's ring settle for four orbits and saves it, so the page can start with clumps already there. About half a minute.
import fs from 'node:fs'; import { Ring, lap } from '../js/ring.js';
const R = new Ring({}), dt = lap(R.a) / 1800; for (let k = 0; k < 7200; k++) R.step(dt); R.step((R.L - R.slip) / R.shear); fs.writeFileSync(new URL('../data/ring.bin', import.meta.url), R.save()); console.log(R.n, 'blocks', 'slip', R.slip, R.state());
