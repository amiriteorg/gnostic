<picture><source media="(prefers-color-scheme: dark)" srcset="assets/lockup-reverse.svg"><img src="assets/lockup-accent.svg" width="345" alt="Gnostic"></picture>

# Gnostic

[Open the atlas](https://gnostic.sh) · Part of [Apostate Research](https://apostate.sh), an independent lab sponsored by [amiriteorg](https://github.com/amiriteorg) · MIT licensed

Ten things drawn at their real size and in their real motion, from a hydrogen atom to a black hole. Every scene is computed from the governing equations or built from measured data, live in the browser. Every part says what you are looking at, then answers the questions it raises: why it happens, how we know, why it matters. Many answers have a button that changes the scene, so you can see for yourself. Click an atom, a branch or a patch of sky and it tells you what it is. Each scene ends with a section called "What is real in this picture" that says what was measured, what was computed, what was assumed and what is false.

![All ten scenes](stills/atlas.jpg)

| Scene | Field | What drives the picture |
|---|---|---|
| Hydrogen | Quantum physics | Exact solutions of the Schrödinger equation, superposed; exact field of the radiating dipole |
| Salt in water | Chemistry | Molecular dynamics of 216 ions and 3,484 water molecules |
| ATP synthase | Biochemistry | Three cryo-electron microscopy structures, every atom, with motion between them |
| Transistor | Electrical engineering | Poisson and drift–diffusion solver, plus one particle per conduction electron, in an atom-by-atom device |
| Neuron | Neuroscience | A traced human cell with its 7,300 spines, solved live in 2,763 pieces; its channels are fitted to recordings of the same cell |
| A stream | Fluid mechanics | The equations of flow around a rod, solved live in 130,000 cells at real size and real speed |
| Saturn’s ring | Planetary science | 8,085 blocks of ice that orbit, collide and pull on each other, solved live |
| The sky | Earth science | Light at eight wavelengths through an atmosphere of true thickness, scattered many times |
| Black hole | Astrophysics | Light rays traced through the Kerr metric |
| Curved space | Mathematics | Exact tilings of hyperbolic, flat and spherical space, seen from inside and lit by a lamp in every room |

## The bench

[gnostic.sh/engine](https://gnostic.sh/engine/) is a bench for real materials. Put things made of iron, gold, glass, marble, water or eighteen other materials on it, heat them, melt them, let ice thaw in a glass, drop them, press on them, hold magnets to them, knock on them, send sunlight through them, cut them open. Look at them by light, with a heat camera, with X-rays or with a laser that shows how they swing, and watch the warm air that rises from them or the stress inside clear ones. Colour, glow, boiling points, how high things bounce and what they sound like are not entered anywhere; they follow from measured properties. The page says what was checked, how far it is off and what is missing.

It needs a browser with WebGPU. `engine/` holds the built page. Its source is written in Rust and lives on the branch `engine`, [with a description](https://github.com/amiriteorg/gnostic/tree/engine/crates/engine) of how it works.

## Run it

```sh
npm start      # serves the folder at http://localhost:8080
npm test       # checks the physics against known values (Node 22 or later)
```

There is nothing to install or build. The atlas needs a browser with WebGL2. Drag to turn, scroll to zoom, shift-drag to move, click to name things, left and right arrows to go from part to part and on to the next scene, space to pause.

## How it is put together

- `js/main.js` is the page: routing, camera, controls, scale bar and the ruler.
- `js/lessons.js` holds the words: every explanation, question and answer, what each answer's button does, and the short definitions. `js/guide.js` puts them on the page.
- `js/scenes/` holds one file per scene, with its physics, its shaders and its note on what is real.
- `js/device.js` and `js/swarm.js` are the transistor solver and its electrons. `js/fin.js` places its atoms, in background threads. `js/stream.js` holds the rules by which water moves, `js/ring.js` those of the ice in Saturn's ring (in a background thread), `js/kerr.js` follows one ray of light past the black hole. `js/sea.js` raises the waves under the sky from the measured spectrum of a wind sea. `js/cable.js` solves the voltage along the nerve cell and opens its synapses, `js/skin.js` grows its membrane and spines, `js/crowd.js` places the cells around it, and `js/grow.js` does both in a background thread. `js/unpack.js` reads the data files (in a background thread).
- `js/bodies.js` draws atoms and ions as exact spheres, blocks of ice with a rough surface, and the membrane of the nerve cell. `js/post.js` does focus, sharpening over time, and tone. Scenes are drawn smaller than the screen and built up over several frames; `js/main.js` picks the size that keeps the motion smooth on each machine.
- `data/` is what the scenes load. `tools/` holds the scripts that made it.

## What the tests check

Normalisation and dipole moments of the hydrogen states; cell sizes and angles of the tilings, the 120 rooms of closed space and the glow of a lamp in mist; Rayleigh scattering and the air column; how voltage fades along a plain cable against the exact formula; the neuron's resting voltage, the number and shape of its spikes and its answers to weak currents against recordings of the real cell, including currents that were not used in the fit; how many synapses it takes; slope, current and electron count of the transistor, from both the solver and the particles; how often the wake behind the rod swings, how hard the stream pushes on it, how long the still water behind it is, and that turning the rod stops the swinging; orbits, collisions, gravity, thickness and clumps of Saturn's ring, and that a moon grows farther out; the black hole's shadow, innermost orbit and conserved quantities; how light bends and how much later it arrives when it passes a mass, and that the steps the picture takes are fine enough; the height, steepness and speed of the waves at sea; and that the page reads its data files correctly. They also check the lessons: every part has its words, and every button and link leads somewhere.

## Sources

- ATP synthase: PDB [6OQR](https://www.rcsb.org/structure/6OQR), [6OQV](https://www.rcsb.org/structure/6OQV), [6OQW](https://www.rcsb.org/structure/6OQW) (Sobti et al., 2020). Its membrane is the equilibrated POPE bilayer shipped with OpenMM.
- Neuron: [Allen Cell Types Database](https://celltypes.brain-map.org/experiment/morphology/562381210), specimen 562381210, © Allen Institute for Brain Science. Its [terms](https://alleninstitute.org/terms-of-use/) allow noncommercial use with citation. The electrical recordings of the same cell come from the same database. Channel kinetics from [Pospischil et al., 2008](https://doi.org/10.1007/s00422-008-0263-8). Synapses and spines from [Eyal et al., 2018](https://doi.org/10.3389/fncel.2018.00181), membrane capacity after [Eyal et al., 2016](https://doi.org/10.7554/eLife.16553), spine shapes from [Ofer et al., 2022](https://pmc.ncbi.nlm.nih.gov/articles/PMC9186112/), their places from [Morales et al., 2014](https://pmc.ncbi.nlm.nih.gov/articles/PMC4107399/), the density of the cells around it from [Alonso-Nanclares et al., 2008](https://pmc.ncbi.nlm.nih.gov/articles/PMC2567215/).
- Stars: NASA [Deep Star Maps 2020](https://svs.gsfc.nasa.gov/4851). Earth by day and night, and its [clouds](https://visibleearth.nasa.gov/images/57747/blue-marble-clouds): NASA.
- Sea: wave heights from [Pierson and Moskowitz, 1964](https://doi.org/10.1029/JZ069i024p05181), steepness from [Cox and Munk, 1954](https://doi.org/10.1364/JOSA.44.000838).
- Salt: simulated for this project with [OpenMM](https://openmm.org), SPC/E water and Joung–Cheatham ions.
- Saturn's ring: how ice bounces, from Bridges, Hatzes and Lin, 1984. The motion follows the local patch method of Wisdom and Tremaine, 1988. Everything in `data/ring.bin` was computed for this project.
- Type: Cormorant Garamond for titles, Inter for text and DM Mono for figures, all under the SIL Open Font License. The files and licenses are in `css/fonts/`.
- Look: black, white and amber (`#FFAC00`), from the Gnostic brand kit. The mark, the lockups and the engraving are in `assets/`.

## License

The code, text and salt simulation are under the [MIT License](LICENSE), copyright Apostate Research. Some files came from elsewhere and keep their own terms:

| Files | Terms |
|---|---|
| `data/neuron.*`, `test/recording.json` | © Allen Institute for Brain Science. [Noncommercial use with citation](https://alleninstitute.org/terms-of-use/). Replace these files before any commercial use. |
| `data/atpase.*` | Protein structures from the Protein Data Bank, [CC0](https://www.rcsb.org/pages/policies). Membrane from [OpenMM](https://github.com/openmm/openmm). |
| `data/earth.jpg`, `night.jpg`, `clouds.jpg`, `sky.jpg` | NASA imagery, free to use under its [media guidelines](https://www.nasa.gov/nasa-brand-center/images-and-media/). NASA does not endorse this project. |
| `css/fonts/` | SIL Open Font License, included beside the fonts. |
| `assets/` | The name, the mark and the engraving of Gnostic stand for this project and are not covered by the MIT License. |

To host your own copy, change the name and route in `wrangler.jsonc` and set `CLOUDFLARE_ACCOUNT_ID` in a `.env` file, then run `npm run deploy`. It publishes the new files first, waits until they answer everywhere, and only then switches the front page, so nobody gets half of two versions. Any static file host works too: serve what `npm run site` puts in `dist/`.

Created in [T3 Code](https://t3.codes).
