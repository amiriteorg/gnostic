# The engine

Real materials on a bench: what they are made of, what happens to them, and instruments that look at them. One Rust core runs in a window and in a browser ([gnostic.sh/engine](https://gnostic.sh/engine/)).

```sh
cargo run --release -p gnostic-bench -- WORLD.txt   # in a window
tools/build-bench.sh                                # the page, into web/bench (needs WebGPU to run)
cargo test -p gnostic-matter -p gnostic-engine      # against paper solutions and an independent tracer
```

A world is a few lines of text:

```text
light 500 lux
ball 20 mm iron 1100 C at -26 0 skin magnetite finish matte
rod 6 x 90 mm copper at 0 20 hold left 1000 C
wire 0.4 x 50 mm tungsten current 11 A at 0 0 12
ball 14 mm gold at 40 0 100 moving 0.2 0 0 spinning 3 z
cube 14 mm ice -5 C at -60 30
```

Places are in millimetres; a third number is a height to fall from. `fixed` holds a thing there. What is made of `neodymium` is a magnet along its own axis, or along another one with `north right`. `film` puts a magnetic viewing film on a block, cube or disc. Lines of their own: `vacuum`, `floating`, `room 20 C`, `gravity 1.62`, `friction 0.2`. `ink 6 mm 500 mg/L at 0 0 40` puts a drop of ink into water, and `dyed 100` in the line of water or ice colours all of it. `press 300 N from 0 0 80` pushes on whatever lies below that place, or in another direction with `along 1 0 0`.

`sun 20 mm from -60 -30 120 to 0 0 0` lets sunlight in through a round opening, `sun 1 x 20 mm from … to …` through a slit, `slits 5 every 7` through five of them, 7 mm apart. `mist 3` fills the air with mist that throws light aside, so that one sees where it runs: 3 of 100 parts in every centimetre. Without a sun it does nothing. That is some forty times as thick as a dense fog outdoors, in which one sees 50 m far, but on a bench light has only a few centimetres to be seen in.

## Three layers, one state

1. **Matter** (`crates/matter`). Twenty-three materials, each a set of measurements with sources: refractive index from ultraviolet to far infrared, heat content through every phase, heat conduction, electrical resistance, density, X-ray attenuation, stiffness and hardness, and for clear ones how much they grow with heat and how stress turns light. White marble is white because light gets lost between its crystals, which no index says; so what was measured there is how much of each wavelength comes back ([ECOSTRESS library](https://speclib.jpl.nasa.gov/), weathered pavement from Naxos). Colour, gloss, glow, emissivity, boiling points and how high things bounce are never entered; they follow. `tools/make-matter.py` builds the tables from the published files.
2. **Laws** (`heat.rs`, `gpu/heat.wgsl`). Every body carries a grid of boxes cut by its true surface. Heat content is stored rather than temperature, so melting takes its latent heat. Heat leaves by radiation, warm air and evaporation; it comes in through held ends, a torch or a current.
   Between bodies, and into the granite of the bench, it takes two ways. `share.rs` finds the surfaces that lie close together and lets heat cross the peaks of their roughness and the air between them ([Song and Yovanovich 1988](https://doi.org/10.2514/3.60)); what is tied together is stepped together, so nothing gets lost on the way. The search may take 2.5 ms of a picture and then goes on in the next one, a tenth of a second later at most. Tests run without that limit, so that fast and slow computers find the same. `gpu/glow.wgsl` sends rays from every patch of surface and counts what it receives from others, over up to eight reflections.
   The card does this in single precision, `heat.rs` does the same in double precision to check it.
   Bodies move by `motion.rs`, on the processor. `form.rs` takes corners, edges and round faces from the exact surfaces and finds where two bodies touch by Newton's method. Flight and spin are followed with the full equations of a rigid body, in steps of a millisecond or shorter up to the next impact. How much speed an impact gives back follows from stiffness, hardness, radius and mass ([Thornton 1997](https://doi.org/10.1115/1.2787319)). Contacts and friction are solved together for everything that hangs together (`hold.rs`), by nonlinear conjugate gradients ([Silcowitz-Hansen and others 2010](https://doi.org/10.1007/s00371-010-0502-6)). Where that is not enough, because something presses a thousand times harder than what lies between weighs, Newton's method finds the speeds of all bodies at once ([Castro, Permenter and Han 2021](https://arxiv.org/abs/2110.10107)). There is a correction for how surfaces bend away from each other, so that rolling loses nothing by itself.
   Magnets, and what they do to iron and to all metals, are in `magnet.rs`, stress in clear things in `strain.rs` and `gpu/strain.wgsl`; see below.
   What begins to melt loses its formula and becomes a form on a grid of cubes (`blob.rs`). `gpu/flow.wgsl` moves its surface as a level set and its liquid by the Navier-Stokes equations for a constant density, with speeds on the faces of the cubes, surface tension as a pressure step at the surface, and `gpu/press.wgsl` for the pressure. What is still solid is one rigid piece in it, which the liquid carries and pushes. `gpu/melt.wgsl` hands heat back and forth between those cubes and the boxes of the heat solver. Density, surface tension and viscosity of eleven molten metals are from Valencia and Quested (2008); water has a part of its own below.
   Warmth makes a liquid lighter and sets it in motion. Ripples need steps of a few ten-thousandths of a second. Once the surface lies still, `gpu/drift.wgsl` takes steps up to a hundred times as long on the same cubes, for the same speeds and heat: the surface is then a lid along which everything slides, and only differences in density lift or sink what is inside. Density and viscosity come from the measured tables at each temperature, with the maximum of water at 4 °C.
3. **Instruments** (`gpu/eye.wgsl`). A spectral path tracer for visible light, the same tracer from 7.5 to 13.5 µm as a heat camera, X-rays along straight lines, a laser that shows what swings, a schlieren camera that shows the air, and a polariscope that shows stress in clear things. All of them look at the same temperatures and the same surfaces.

`desk.rs` holds what a window needs: time, tools, view, and how much the card can do in a sixtieth of a second.

While nothing changes, a picture may take 40 ms instead and is sharper for it. What a scene does not hold (things that have melted, water, ink) is left out of the programs that draw it: on a Radeon 890M, more than half the time used to go into asking about melts where nothing had melted. Browsers translate the program with melts as well, after all others, so that it is ready when something begins to melt. Where a whole picture does not fit into those 40 ms, it keeps its size, and only every second, fourth or eighth tile of 8 × 8 pixels gets new light at a time, each in its turn. `tests/sun.rs` compares such a picture with one that was always drawn whole: it is as bright to 6 parts in 10,000.

## What was checked

| Check | Result |
|---|---|
| Cooling ball, series solution | worst place 0.46 % of the drop |
| Melting front, Neumann's solution | 10.056 mm for 10.055 mm |
| Rod with one hot end | within 0.4 % |
| Glowing wire: electric power against radiation | within 0.2 % |
| Heat lost against heat missing | 5 parts in 10¹⁴ |
| Card against double precision | mean 0.001 K, single boxes 0.01 K, 3.8 K where a front is melting |
| A torch on ice: the hottest place while it boils away | 374 K for 373 K; card and double precision 0.6 K apart at worst |
| Two blocks that become one piece | within 1.2 K of the paper solution on the way, 0.02 K at the end |
| Heat handed from body to body, and into the bench | arrives to ten digits in double precision; the card differs by 0.003 K in the worst box |
| Air under a ball on the bench, against its integral | within 0.3 % |
| Granite warmed from above | 44.2 K for 43.7 K |
| Radiation between two squares, and between two balls | 4.253 W for 4.255 W, 0.4727 W for 0.4733 W |
| A closed hollow of any metal fills with black light | within 3 % |
| A hot ball in a tray on the whole bench: heat missing against heat reported | 2 % |
| Boiling points of eight elements | within 2.5 % of the CRC Handbook, which played no part in them |
| Light against an independent tracer in double precision | whole pictures 0.1 %, patches of 8 × 8 points 0.3 to 0.8 % rms; with much glass in it 0.5 % and 1.2 % rms, worst 5.5 % |
| Bodies in a furnace as hot as they are | vanish from the heat camera, 0.17 % at worst over 4 × 4 pixels |
| Glow of tungsten at 900, 1500 and 2500 K against Planck's law | within 0.01 % |
| Throw, slide, and ball, rod and tube rolling down a slope | same to six digits |
| Ball swinging in a hollow | 0.41122 s for 0.41119 s, no swing lost |
| Disc rolling on its edge, Euler's equations | 9.215 rounds a second for 9.222 |
| Block spinning in free flight, four seconds with flips | energy to a millionth, momentum exact |
| Push through a row of five balls | speed of the last one exact, momentum exact |
| Drops of aluminium, gold and silver at rest, Young and Laplace | 10.30 mm high for 10.25 mm, 4.77 for 4.69, 5.01 for 4.95 |
| Surface of a melt at the wall of a cup, Young and Laplace | dips 1.84 mm for 1.85 mm (aluminium in a 12 mm cup); silver and gold within 1 % too |
| Swing of a free drop, Lamb's formula | 40.3 ms for 40.1 ms |
| A cube that melts into a puddle on the bench | volume to 0.1 %, heat to 1.5 % |
| Puddle of water on glass, Young and Laplace | covers 1,116 cubes of the grid for 1,129, the same beside the edge of a block |
| Its edge, let go at an angle between the two at which it moves | stays where it is, to 4 % of the area |
| Level water in a cup, at any height within a cube | lies still to 0.02 cubes |
| Water in a glass with a rod and a coin | level after 7.6 s, 31.18 mm high for 31.17 to 31.34 |
| Hot water poured into a glass with a copper rod | the heat that is gone after 15 s is the heat that was reported, to 0.1 % of all there is |
| Water that a ball dips into and leaves again | rises by 1.04 cubes of the grid for 1.14 |
| Ice in a glass of water, after its fall | 91.92 % of it under water, for 91.87 by its weight; no water lost |
| Start of a ball in water, which has to take half its own volume of water along | 3.922 m/s² for 3.923 |
| A square box of air, warm on one side and cold on the other ([De Vahl Davis 1983](https://doi.org/10.1002/fld.1650030305)): heat across for Rayleigh numbers of 10³, 10⁴, 10⁵, 10⁶, as a multiple of what conduction alone carries. 1.118, 2.243, 4.519, 8.800 | 1.119, 2.253, 4.547, 8.934 |
| A cube of ice that melts away in a glass of water: what ice and water weigh together, and the heat of both | the same to a microgram, and to 2 % of what the ice took up |
| Ice under a weight on its own water | the film grows to 33.5 µm for 33.0 by hand |
| Ice of 14 mm on warm copper | loses 5.8 mm in 10 s; the paper solution for its film says 5.0 to 6.1 |
| Edge of a 4 mm drop that has fallen on glass | 2 % off a circle |
| A film of oxide against all waves in it added up one by one, and against its field matrix | nine digits; on the card 0.05 % straight on, about 1 of 100 slanted and up to 12 where light all but grazes |
| Oxide that grows on the card against double precision | 0.7 % at worst, where one oxide takes over from another |
| Fields of round magnets, rings and blocks against the poles on their faces added up one by one | within 0.2 % |
| Pull between a magnet and a plate of iron that is all but infinite, by its mirror image | 378.23 g for 378.23 g |
| A magnet in a copper pipe against rings of current worked out one by one | within 0.5 % |
| Magnets and iron that fly past each other: energy | off by at most 0.6 % of what the field holds; iron that passes with 2 mJ has them again to 0.05 % |
| Iron that jumps to a magnet, bounces and rolls to rest | never has more energy than at first |
| An iron ball that spins in a field against the heat of the currents in it | 13 to 22 % too much, of which 19 % is that the ball of boxes is magnetised 9 % too strongly |
| Magnetic viewing film against the slow tracer | whole picture 0.1 %, patches 0.6 % rms, worst 2.3 % |
| Tones of a ball (Lamb 1882) and a cube (Lamé) | within 0.2 % and 0.1 % |
| Tones of a free square plate, a hundredth as thick as wide ([Porter](https://people.maths.bris.ac.uk/~marp/abstracts/free-edge.pdf)) | within 1 %, lower as it is not quite thin |
| Air pushed by a swinging ball, against its formula | within 4 %, mostly 1 % |
| Energy of the tones after a blow | 10 to 40 % of what it brought, never more |
| Still places of a bar 200 mm long, theory of beams | 22.43 and 77.55 % of its length for 22.42 and 77.58; 13.20, 49.98 and 86.78 % for 13.21, 50 and 86.79 |
| Laser picture of a ringing block, cup, tube, lens and disc against every point worked out in double precision | 0.32 % rms for the block, 0.11 to 0.15 % for the others, worst point 1.6 % |

### Sound

`chime.rs` finds the tones of a body from the full equations of elasticity in three dimensions. What was turned on a lathe is a slice through its axis, cut into elements with polynomials on them, once for every number of waves around the axis; blocks, prisms and nuts are sums of polynomials over the whole body ([Visscher and others 1991](https://doi.org/10.1121/1.401643)). `sound.rs` solves the wave equation in the air on the surface of the body for each tone: it says how loud the tone is in every direction, and how fast it fades by that alone.

`choir.rs` listens. It runs beside the bench on a clock of its own, in the browser as a worker, and is told of every blow. It follows each blow while it lasts, with the dent that both bodies leave in each other and all their tones giving way at the same time, and adds the click of the air when a body is thrown or stopped ([Koss and Alfredson 1973](https://doi.org/10.1016/0022-460X(73)90035-7)). A tone then fades by what the material turns into heat, what goes into the air, and what every place of touch swallows. Such a place holds the body with the stiffness that Hertz gives it and loses what was measured on dry steel, 17 % of critical damping at 0.1 N and 3 % from 1 N on ([Shi and Polycarpou 2005](https://doi.org/10.1115/1.1857920)).

`cargo run --release -p gnostic-engine --example listen -- WORLD 2 out.wav` writes what a world sounds like and says which tones its bodies have.

| Against measurements | Here |
|---|---|
| Five aluminium discs, 25 to 68 mm wide, 3,525 to 25,954 Hz ([Dong and Liu 2026](https://arxiv.org/abs/2610.29194)) | 0.01 to 0.93 % lower, nothing fitted |
| Aluminium bar, 500 x 50.4 x 25.2 mm, five tones of bending ([2021](https://arxiv.org/abs/2104.14128)) | 1.4 to 2.0 % lower, as far off as the beam theory in that paper |

### Laser

A picture that gathers laser light for many swings has a place at `J₀²` of its full light, where `J₀` is taken of how far the phase of the light swings there ([Powell and Stetson 1965](https://doi.org/10.1364/JOSA.55.001593)). Several tones at once multiply. From one dark ring to the next, a place swings 133 nm farther to each side, for light of 532 nm that comes and goes the same way. A thing that moves as a whole while the picture is taken, 1/30 s, smears its own light. `choir.rs` says which six tones swing farthest, `chime.rs` gives each one's pattern, as polynomials or as a table over the slice, and `shine` in `eye.wgsl` puts them together. The grain is speckle: two patterns on top of each other, one for each direction in which light can swing.

### Water and ice

Heat content, vapour pressure, conduction and viscosity of water and ice are the international standard ([IAPWS](https://iapws.org)), computed by its own equations; how light goes through ice is from [Warren and Brandt (2008)](https://doi.org/10.1029/2007JD009744). Water flows by the same solver as molten metal. Because it wets what it lies on, more counts:

- Its edge stays where it is as long as it meets the ground at 25 to 55 degrees, creeps on above that and draws back below. Measured angles lie anywhere from 10 to 80 degrees, depending on how clean the ground is, so these two are a choice.
- Ice lies on a film of its own water that is far thinner than a cube of the grid. `squeezed` in `share.rs` works out how thick the film is from the weight of the ice and what its water already carries, by the flow between two close plates. The heat goes through a film of that thickness, and the drag of the film slows how the ice slides. In the picture it is as thick as one cube.
- What is free to move in a glass of water moves on the processor (`bath.rs`). It is carried by the weight of the water it pushes aside, takes water along when it gets faster ([Lamb](https://archive.org/details/hydrodynamics02lambgoog), for an ellipsoid with the same three shadows), and is held back as was measured: balls after Brown and Lawler (2003), everything else after [Hölzer and Sommerfeld (2008)](https://doi.org/10.1016/j.powtec.2007.08.021). For the water on the card it is a wall that moves (`gpu/wade.wgsl`), so the water makes room, splashes and closes.
- Water goes along with a round thing that it wets, and takes no air down with it below some 7 m/s ([Duez and others 2007](https://doi.org/10.1038/nphys545)). From edges and flat sides it comes off, and there it leaves a hole.
- Ice in a glass stays one body with exact surfaces while it melts away (`thaw.rs`). Whenever another hundredth of it has molten, it gets a new form: each side goes back by as much as the heat on it has molten, and flat sides bend, as edges melt from two sides, until the piece is an egg. Its boxes are cut anew and hand on what they hold, and the molten part goes into the water with its cold. The last crumb dissolves.
- The layer in which water next to a wall is warmer or colder than the rest is often thinner than a cube. `soaked` in `share.rs` therefore takes how thick it is from the laws for still liquids (Yovanovich 1987, Churchill and Chu 1975) and lets heat cross as much of it as lies between the wall and the middle of the next cube. Currents, and where the heat goes from there, are the solver's.
- Above its rim a glass goes on unseen for the water, so that splashes fall back into it.
- Ink (`gpu/ink.wgsl`) is water with methylene blue. It lies in cubes half as wide as those of the flow and is carried along by it, third order with a limiter, so that edges stay sharp and nothing overshoots. What the cubes lose or gain at the surface is made up for after every picture: the milligrams stay the same. Ink makes the water heavier by 0.35 of its own weight, which is an estimate, and that weight pulls in every step of the flow. Dyed ice gives its dye off where it melts. How much light the dye swallows was measured ([Prahl](https://omlc.org/spectra/mb/mb-water.html)); the tracer adds it up along the way of every ray, in up to 24 places.
- Light goes through water, ice and glass that stand in one another, with the right step in the index at every border. In a scene with water, the tracer remembers which bodies it is in.

| Against measurements | Here |
|---|---|
| A disc pushed into water at 1 m/s: when the hole behind it closes, over √(radius / gravity). 2.3 (Glasheen and McMahon 1996), 2.49 ([Bergmann and others 2009](https://arxiv.org/abs/0804.0748)) | 2.24 and 2.23, for radii of 20 and 10 mm |
| Where it closes, over radius · √Froude number: 1.10 (Bergmann) | 1.19 and 0.86 |
| How wide it gets: 1.3 radii (Bergmann, at a Froude number of 3.4) | 1.5 and 1.7, at 5.1 and 10.2 |
| A hot copper ball of 16 mm and a rod of 8 mm in still water: the heat they lose in 5 s by the laws of Churchill (1983) and Churchill and Chu (1975) | 15 % less, 10 % more, with cubes of 1.6 mm |
| A ball of ice, 14 mm, held in water of 20 and 40 °C, until it is 9 mm wide: how fast it melts by the law of Churchill (1983) | 1.24 and 1.12 times as fast, the same on every card that was tried; the law is right to 10 or 15 parts in a hundred, and the skin of cold water on the ice is no wider than a cube |
| A glass ball that sinks, Reynolds number 367 ([Mordant and Pinton 2000](https://doi.org/10.1007/PL00011074)) | 372 |
| Teflon of 6, 10 and 20 mm, steel of 14.4 and 16.7 mm in water with glycerol: 0.33, 0.47, 0.67, 1.26, 1.29 m/s ([Hagemeier and others](https://arxiv.org/abs/2009.02250)) | 0.31, 0.47, 0.71, 1.27, 1.32 m/s |
| Four floating discs that bob 5.77, 4.08, 3.83 and 3.12 times a second ([formula that fits the readings](https://arxiv.org/abs/2501.04857)) | 5.73, 4.05, 3.80, 3.11 |

| Ink | Result |
|---|---|
| A ball of ink, 16 mm wide, 2,000 mg/L, sinks for 1.5, 2.1 and 3 s. By waves instead of cubes, in a box without walls: 4.3, 7.9 and 14.1 mm | 3.8, 7.2 and 13.1 mm |
| The milligrams in it meanwhile | the same to two parts in a million |
| A dyed cube of ice that melts away in water: dye in the water, for what was in the ice | 99.6 % |
| Light through inked water and dyed ice, against the slow tracer | both 0.1 % apart as a whole |

### Air

`gpu/air.wgsl` works out the air around and above things, in about 300,000 cubes, as long as the schlieren camera looks at it or something warm or cold stands where it can reach something else through the air. It is still at first. Its pressure is the same everywhere but for traces, so its density says how warm it is, and next to something that glows it is no small change but a factor of four. What is kept of every cube is therefore how much lighter it is than the room, as a share: the heat of a joule adds the same to it at any temperature, and what was put in can be found again by adding it up.

- Heat comes from the patches of surface that `glow.wgsl` uses too, by the same laws that cool the bodies, in every step. It makes the air wider, and the pressure has to let that much out. Vapour counts with what it takes off the weight of the air.
- Lightness goes along with the air, third order with a limiter, and spreads by conduction. Speeds are carried along by MacCormack's scheme ([Selle and others 2008](https://doi.org/10.1007/s10915-007-9166-4)). Conduction and viscosity follow Sutherland at each temperature.
- The pressure is solved with the density that each place has, on four grids, each twice as coarse as the last. A wall may run through the middle of a wide cube; each cube then goes with the wide one on its own side, and the faces between two wide ones are the sum of all that lies between what goes with the one and with the other.
- Bodies close part of the faces of the cubes they cut, and push the air with the speed they have there. What is thinner than a cube closes one face, exactly where it lies.
- By being carried no air gets warmer or colder than what is around it, and by touching something no warmer than that. Steps follow the fastest air, and grow slowly from one to the next.
- Outside the grid is the room. It wanders by one or two centimetres a second, which is a choice. Without that, plumes stay as even as no room lets them.

What warm air brings to other things (`gpu/give.wgsl`) cannot be read off at the surface: the layer in which heat goes over is thinner than a cube. Here too the laws for single bodies have to help. They know what a body does to its own air but not what others have done to it. So the air keeps its lightness in four parts, by whose warmth it is. What others brought to a patch of surface is as warm as that surface would get if it gave off nothing ([Moffat 1998](https://doi.org/10.1016/S0142-727X(97)10014-5)), and against that it gains or loses. How readily follows from how fast air comes to the body: [Yovanovich (1988)](https://doi.org/10.2514/6.1988-743), for what is long and lies across [Churchill and Bernstein (1977)](https://doi.org/10.1115/1.3450685), put together with still air by the third power ([Churchill 1977](https://doi.org/10.1002/aic.690230103)). What goes into the one comes out of the other. When nobody looks at the air it gets an eighth of the time of each picture and is then up to some seconds late, more if time runs fast.

The camera sends level, parallel light through all of it and adds up how far each ray is turned to the side, by an index of 1.000272 for air at 20 °C ([Ciddor 1996](https://doi.org/10.1364/AO.35.001566)). In place of the usual blade it has a filter that gets darker evenly, as [Settles (2001)](https://doi.org/10.1007/978-3-642-56640-0) describes, so that strong bends keep their shades. How strongly it shades is set by the hottest or coldest thing.

| Air | Result |
|---|---|
| A thread of warm air over a ball of 4 mm at 60 °C, far up: 0.1131 m/s for a point of heat. The equations of [Fujii (1963)](https://doi.org/10.1016/0017-9310(63)90015-2), solved for this air by a program of their own | 0.1113 m/s, 113 mm above the ball |
| How fast it gets cooler with height, by the same solution | 1.007 times as fast |
| Balls of 20 mm at 600 and 1,100 °C: heat that comes by 125 mm higher, for what went in | 12.10 W for 12.10, 23.41 W for 23.44 |
| What went in, for what the law of the ball says | 12.10 W for 12.31, 23.44 W for 25.22: air as warm as the surface takes no more |
| Two tubes of 28.5 mm, one above the other, both 50 K warmer than the room: what the upper one loses, for what it would lose alone, at 2, 3 and 5 diameters. [Tokura and others (1981)](https://muroran-it.repo.nii.ac.jp/record/7957/files/r10-3_433.pdf) measured 0.85, 0.985, 1.145 | 0.825, 1.028, 1.199 |
| The same at 2 diameters, the upper one only half as warm. Measured 0.39 ([Sparrow and Niethammer 1981](https://doi.org/10.1115/1.3244520), as quoted by others) | 0.43 |
| What the air takes from one ball and brings to another | 2.319 J and 2.318 J |
| Air around and in cups, plates on a slant, tubes with a bore of 1 and of 17 mm, wires and lids, in 30,000 to 1,000,000 cubes: the warmest of it, above the room, for the warmest surface | 1.01 times at most |
| What a disc, a cube, a rod and a plate take from something hot below them, in 300,000 cubes, for what they take in 2,000,000 | 0.95, 0.93, 0.88, 1.10 |
| The same for a wide plate over a hot cup, whose air inside is mixed too much | 0.70 |

### Stress

Weight, pushes and uneven heat strain a body. In what is clear (glass, silica glass, polycarbonate), `strain.rs` works out how: each body is cut into boxes, every face between two of them knows how far matter has moved there, and conjugate gradients look for where all forces balance. `gpu/strain.wgsl` does the same on the card, for up to 130,000 boxes. What pushes is what `motion.rs` finds at every touch, together with the weight, the `press` lines and the fingertip of the page. Forces that do not balance make the whole body faster and strain it only as far as its own weight resists. The temperatures are those of the heat grid.

The picture is that of a circular polariscope: a white lamp behind, two filters, and the bench dark. Stress makes light that swings along it faster or slower than light that swings across. Along every ray this is added up, turn by turn, for 16 wavelengths from 400 to 700 nm. How strongly stress turns light was measured on plate glass and fused silica by Sinha (Phys. Chem. Glasses 19, 69, 1978); for polycarbonate it is [78 per TPa](https://www.doitpoms.ac.uk/tlplib/photoelasticity/index.php), with 17 % of change across the colours ([Cloud 1970](https://doi.org/10.1364/JOSA.60.001042)).

| Check | Result |
|---|---|
| Bent beam, Bernoulli | 0.8 % of the greatest stress at worst |
| Middle of a pressed disc, Hertz: −6, +2 and 0 times P/πDt | −6.07, 2.01, 0.00 |
| Ball with a warm heart, Timoshenko and Goodier, 20,000 boxes | 1.5 % rms |
| Ring that is warmest at its hole | 0.7 % rms inside, 3 % beside a round surface, 7 % in the boxes that it cuts |
| Colour of a pressed post, by hand from the measured numbers | within 0.006 of white |
| The card against double precision | 0.14 % with forces, 0.34 % with heat |
| Twelve discs in a box under a press | bench and walls carry what weighs on them, to 1 part in 10⁵ |

Boxes that a round surface cuts say little about the stress in them. There, a plane is laid through what the whole boxes around them say. A force at a corner or along an edge is spread over at least one and a half boxes, so right beside a touch the stress depends on how fine the boxes are; the reading "where it is worst" leaves out the boxes that are touched themselves.

Nothing breaks or gives way: the page only says when it would. Glass has one strength here, 41 MPa, which half of all panes bear for a minute; a scratch makes it a fraction of that. Glass that gets soft stops bearing anything, but when it gets hard again it is as if nothing had been, so tempered glass cannot be made. Things are strained but do not change their shape, no light is bent on its way through, and crystals (diamond, sapphire, ice) are left out, since stress turns light differently along each of their axes. Walls thinner than about two boxes are left out as well. Strains travel at once; a blow sends no waves.

None of this was compared with a measured picture yet: only the coefficients are measured.

### Sunlight

An eye that looks backwards along the light would hardly ever find the sun behind a prism. So this light is followed the way it runs (`gpu/sun.wgsl`): from the opening, in small pieces of one wavelength each, through glass and water and off metal, by the same rules as in the eye (`gpu/optics.wgsl`). Where a piece lands on the bench it is counted in a cell 0.05 to 0.5 mm wide, for the gloss of the bench apart; in mist it is counted along its way, too, as it is thrown towards the eye. Where the mist throws it aside, by chance, it runs on in another direction, as often as that happens: mostly nearly straight on (Henyey and Greenstein 1941, with a mean cosine of 0.75). `gpu/settle.wgsl` adds up the pieces of all pictures since something moved last, and evens out cells where fewer than 50 have landed. The eye then reads this map, so bench, mirror images and the view through glass all show the same light.

Where a piece of light lands on something rough by way of glass or a mirror, no map would be fine enough for every shape. There it is counted at once in the pixel where the eye sees that place, for as much as the surface throws that way. The same is done with light that comes by way of mist or polished metal, if it lands on something rougher than that. What came straight from the opening the eye finds by itself. Whatever is counted in one of these ways, the eye does not count again.

The Sun is a disc 0.53° wide that gives 100,000 lux, with the colours of daylight (D65). Dispersion is nothing of its own: every wavelength has its measured index.

| Check | Result |
|---|---|
| All light through an opening onto the bench, and through a glass plate with everything that runs to and fro in it | 29.862 lumens for 29.862, 1.1248 for 1.1249 |
| Where the colours of a prism land, 55 mm behind it, by Snell's law for every nanometre | within 0.002 mm for red, green and blue |
| The same for a glass of water, 40 mm wide, hit 8 mm beside its middle, 45 mm behind it | within 0.004 mm |
| The bright curve in a mirror-bright ring, 54 mm wide inside, by following single ways on paper | in the same half millimetre on four lines, and behind it as bright within 4 % |
| The rainbow that a rod of silica glass sends back, by Descartes' way of reckoning with today's numbers | 70 mm away right to half a millimetre, as much light within 5 %, nothing beyond its edge |
| A narrow beam down through 6 cm of mist that lets half of it pass: light in five rings up to 4 cm around it, by following single ways on paper | each within 2 %, the beam itself within 0.1 % |
| How bright a beam in thin mist looks from the side, by formula, in three directions | within 4 % |
| Light that has come through a pane, on copper and on marble, for the light that comes without the pane: by Fresnel 0.9294 | 0.9321 on matte copper, 0.9323 on satin copper, 0.9310 on marble |
| What mist throws beside a beam, on marble and on the bench, for what was counted there | 1.025 and 1.009 |
| Sunlight on a bare bench, a glass ball, a gold ring and rough copper in the independent tracer, which follows light backwards, so with a sun 10° wide | whole pictures 0.4, 0.7, 0.1 and 2.1 %, patches 0.8, 4.2, 2.6 and 12 % rms; the last one is mostly the grain of the slow picture, with five times as many rays 0.2 and 3.8 % |
| The same, where light falls on other things: through a glass ball onto copper and marble, off a mirror onto iron, off a gold ring onto marble | whole pictures 3.9, 0.7, 0.8 and 1.3 %, patches 5.3, 4.1, 4.7 and 1.7 % rms; the first one is 1.4 and 3.0 % with five times as many rays |

Light that has come by way of glass or metal shows on things only where the eye sees them straight, not in a mirror, through glass or under water; on the bench it shows in all of these. Light does not spread inside marble: it comes out where it went in, while in a real slab it gets some millimetres further. Mist fills a box around the things, a quarter wider than the sharp map of the bench, and thins out at its border. The light of the room makes it glow evenly, without shadows, and light that the bench throws back does not light it. The sharp map reaches as far as the things and a little beyond, a coarser one four times as far. Waves of light do not bend around edges here. The shape of the openings is there, the blind is not.

What is not thrown back or let through turns into heat. Most of that light nobody sees, so for it other pieces are sent, 65,536 for every picture (`gpu/bask.wgsl`): each with the same part of the energy, and with a wavelength between 300 and 4,000 nm out of the spectrum of direct sunlight in ASTM G173-03 ([copy](https://raw.githubusercontent.com/pvlib/pvlib-python/main/pvlib/data/ASTMG173.csv)). In it 100,000 lux come with 927 W/m². They run through the same things by the same rules, with the measured index at their own wavelength. A piece ends in the box of heat behind the surface that swallows it, or somewhere along its way through glass, water or ink, by chance and by Beer's law. `gpu/store.wgsl` makes joules for each kilogram and second of them. While something moves or melts the newest pictures count most; once all stands still, four million pieces are gathered. A shutter at the opening can be closed.

| Check | Result |
|---|---|
| The part of sunlight that ten polished metals keep, by Fresnel's law and their measured indices, added up over the spectrum on paper | within 0.0002 for all: silver 0.020, aluminium 0.078, copper 0.123, gold 0.149, platinum 0.310, nickel 0.331, chromium 0.353, iron 0.437 (with the thin oxide it always has), titanium 0.438, tungsten 0.442 |
| The part that stays in 10 mm of something clear, both faces and the ways to and fro in it included | glass 0.241 for 0.241, ice 0.193 for 0.193, polycarbonate 0.178 for 0.177, silica 0.014 for 0.014, diamond 0.011 for 0.011, sapphire 0.0086 for 0.0082 |
| All light accounted for: what things and the bench keep and what goes off into the sky | 1.0000 |
| Heat in an iron disc and in a glass of water, for what the sun brought and what they gave off | 1.27 J for 1.25 J, −13.1 J for −13.3 J, of which the sun brought 20.8 J |

Measured surfaces take up more than a perfectly clean and smooth one: [tables](https://www.engineeringtoolbox.com/solar-radiation-absorbed-materials-d_1568.html) give 0.18 for polished copper and 0.30 for polished aluminium. White marble keeps 0.15 here and 0.44 there, since its colour is known only for light that can be seen, and impurities and pores are left out. Heat comes into a whole box at once, so where a lens gathers light the surface is no hotter than the box below it. The light of the room warms nothing.

### Magnets

A magnet is magnetised evenly along one axis. Its field is known by formula: a ball, a cylinder or ring ([Derby and Olbert](https://arxiv.org/abs/0909.3880)), or a block. Magnets act on each other through the poles on their ends. How strong they are, and how that falls with heat, is from [the maker's sheet for N42H](https://www.arnoldmagnetics.com/wp-content/uploads/2017/11/N42H-151021.pdf), up to 120 °C; from there both remanence and coercivity are led to nothing at the Curie temperature. Where the field against a magnet is more than it withstands, it loses strength for good.

Iron and nickel are cut into about 300 boxes. Each is magnetised along the field of the magnets and of all other boxes, up to the measured limit at its temperature. Boxes of one piece act on each other as blocks averaged over each other; boxes of two pieces act as balls, the closest ones eighth by eighth, so that both sides of every pull are the same to the last digit and none gains energy from the other. When the magnetisation of a layer of boxes changes, the currents round that layer hold it back.

In every other metal a moving magnet drives currents through a net of boxes, or of rings and wedges for what was turned on a lathe. Their brake is worked out for all six ways a magnet can move and solved together with its speed at the end of each step.

The viewing film is a cloud of flakes that lie along the field, as in [the films that are sold](https://en.wikipedia.org/wiki/Magnetic_field_viewing_film), drawn with the microflake model of [Heitz and others (2015)](https://doi.org/10.1145/2766988). The processor works out the direction at 128 × 128 places whenever something has moved.

| Against measurements | Here |
|---|---|
| Six magnets sinking through a copper pipe, 6.9 to 24.7 cm/s (Derby and Olbert 2010) | 3 % slower on average, 1.8 to 8.7 % off |
| Push between two magnetic rods at 17 distances, 195 to 12.5 N ([data](https://zenodo.org/record/5137942)) | 5 % rms, with their strength fitted as 1.378 T |
| Magnetisation of iron and nickel up to 0.98 of the Curie temperature (Crangle and Goodman 1971) | within 0.015 of the whole, 0.03 for nickel at the very end; the two numbers of the formula were chosen to meet them |

Coarse boxes cost something. A disc of 20 x 8 mm on a plate of iron is held with 104.5 N, where its mirror image gives 115.9. The far pull on a ball of iron is 9 % too strong. Two balls of iron that touch, under a magnet, hold with 19 N at 300 boxes and 21.6 N at 2,000, and that depends by some 8 % on how the grid lies.

### Oxide on iron

`crates/matter/data/oxide.json` holds how fast it grows: the seconds until it is 100 nm thick, and the power of its thickness that the time goes by, from 100 to 900 °C. Up to 570 °C both are fitted to 43 readings from two sources that share nothing: colours of electrolytic iron (McAdam and Geil, 1939) and weights (Desgranges and others, 2004). The thickness that belongs to a colour comes from the optics of iron, haematite and magnetite in `matter.json`, laid over the reflectance that McAdam and Geil measured for straw, brown and blue. Only the thickness was free there: 4.2, 16.7 and 40.6 nm, off by 1.4, 2.2 and 2.5 of 100. The law is then typically 1.29 times too thick or too thin, from 4 nm after two weeks at 100 °C to 30 µm after eleven days at 500 °C. The readings are in `crates/matter/tests/oxide.txt`.

The film sits on the boxes of the heat grid. In the picture, film and metal together answer like one surface with an index of its own (`under` in `eye.wgsl`), which is exact straight on. In the heat, tables for ten thicknesses say how much more the surface radiates and takes.

### Against measurements by others

`crates/matter/tests/measured.txt` holds 466 values for bare, smooth metal from 21 papers, 1916 to 1967, most of them by way of [EKHI](https://thermomat.ehu.eus/ekhi). They were used for one thing: where several papers give the optics of copper, gold, nickel and titanium, the nearest was taken. The number is what the engine says divided by what was measured, in the middle of each series.

| Metal | Emissivity here ÷ measured |
|---|---|
| Tungsten, all heat, 300 to 3540 K | 1.01 (Langmuir), 1.21 (Allen) |
| Tungsten, visible light, 1600 to 2800 K | 1.13 (De Vos), 1.03 and 1.05 (two others) |
| Iron, 1.2 to 15 µm | 0.98 |
| Nickel, 620 to 1600 K | 0.99, 1.00, 1.08, 0.89, 0.88; at room temperature 0.75 |
| Platinum | 1.04, 1.08, 1.13 |
| Titanium | 0.95, 0.94; commercial wire 0.71 |
| Copper, 0.44 to 2.5 µm, electropolished | 1.05; the reflectance is never more than 3 points off |
| Gold, visible | 0.96, 0.97 |
| Silver and gold films made in ultrahigh vacuum, mostly infrared | 1.7 and 1.5 (about 1 % where they gave off about 0.5 %) |
| Polished plating of silver, gold, copper, room temperature | 0.60, 0.54, 0.35 |

Joints: `crates/engine/tests/joints.txt` holds 86 values that [Hegazy](https://uwspace.uwaterloo.ca/handle/10012/10844) (1985) measured between blocks of rough stainless steel. Here, in vacuum, 0 and 1 % less heat gets through on average in two sets (single values up to 19 % off). In nitrogen it is 7, 10 and 13 % less in three sets. His blocks were pressed together a hundred times harder, or more, than things lie on this bench.

Bounces: copper balls of 9.4 mm dropped on steel by [King, White, Maxwell and Menon](https://doi.org/10.1209/0295-5075/93/14002) (2011) kept 0.79, 0.74 and 0.67 of their speed at 0.13, 0.26 and 0.64 m/s, as read from their figure. Here they keep 0.82, 0.71 and 0.57.

## What is missing

**Two faults that are mended:** on cards by NVIDIA under Vulkan, hot water in a glass used to stop the card. A loop in `soaked` (`optics.wgsl`) began and ended at the same number for all ways that the card follows at once, and the driver (576.65, Windows) went round in it for ever. Since it begins at a number that is read for each way by itself, 7 long runs out of 7 and all 51 tests that were tried have passed there. On Windows everything here still uses Direct3D 12 until more cards have been tried. There, on a card by AMD (Radeon 890M, driver of June 2025), warm water used to lose part of its heat: after the old compiler (FXC) had translated `carry` (`drift.wgsl`), a question that was already answered got another answer inside a loop. Now nothing is asked twice. Browsers translate with a newer compiler (DXC) and never had this fault.

Magnets: iron keeps nothing when the magnet goes, and pulls the same whichever way it was magnetised before. A magnet weakens as a whole, by its mean temperature. No currents run in magnets and graphite, and the heat of all these currents is added up but does not warm anything (it would be some millionths of a kelvin). The field that currents make in one metal does not reach the next. Copper, titanium and glass are taken for not magnetic at all. The field of the Earth is not there, and a current in a wire makes none.

Sound: no echo but the one from the bench, which makes no sound itself. The net around a body is coarse: blocks and discs are within a decibel of a finer one, but the main tone of a thin glass is 2 dB too quiet, and single high tones of it are up to 7 dB off. Bodies do not set each other ringing, and what goes into their tones is not taken from the bounce. The loss inside aluminium, copper, silver, iron and glass was measured, on other pieces than these; for all others it is assumed, and it does not grow with heat. A contact is taken to be a spring that never opens.

Laser: everything is dusted white, and light goes from the laser to a thing to the camera, no farther. Six tones at most are followed. Each has the pattern of a body that hangs free, also when it lies on something.

Bodies move as if they were rigid: they keep no dents and do not break, and the stress in clear ones changes nothing about how they move. Air does not slow them down. Friction (0.35) and rolling resistance (0.001) are the same for all materials and were chosen. The hardness of the stone bench is an estimate. It looks like polished gabbro, with crystals strewn at random; its brightness and its gloss are chosen, and heat runs through it as through granite. How readily a melt spreads is chosen, not measured: its edge creeps on above 140° and draws back below 115°, for every metal on every ground, and for water between 25 and 55°. What is still solid in it sinks upright and cannot tip. Water carries what is in it, but its currents and waves push nothing along, and an open cup counts as full of it. Ice that melts away in a glass goes back as one smooth shape: real ice also gets a waist, hollows and steps where streams run along it, and has bubbles and cracks. Nothing is slowed down by how narrow its glass is. A wall thinner than a cube of the grid is taken for one cube. Water that boils makes no bubbles, and ice cannot be seen inside its own water. Ink spreads only by being carried and by the width of its cubes, a little faster than in life; it keeps to its own glass, and no heat camera or X-ray sees it. Melts do not mix where they meet, a surface that is warmer at one end pulls nothing along, currents by warmth are damped too much while the surface still moves, and melts shine as the solid does. What has melted, and what holds it, cannot be carried. Thin sheets, wires, and what is heated by a current or held at a temperature keep their shape when they melt. Solids do not grow with heat; all of the growth comes in melting. What boils away is not missing afterwards. Flat undersides are perfectly flat, so things lie closer to the bench than most real ones. Air that moves pushes nothing, and it does not know of the flame of a torch. How well it takes heat from a surface and brings it to one is a rule from experiments for single bodies, stronger only on the side that the stream meets; and nothing gives off less because its own warm air gathers in it, as in a cup. The bench takes up heat as far as 20 mm around the places where things started, not beyond. Only iron oxidises, in air and unless it has a `skin`; its oxide is taken for an even mixture of haematite and magnetite, never flakes off, takes nothing from the metal, and comes off where that melts. Air is a rule from experiments (about 15 %). The optical data of metals were measured at room temperature; only their free electrons are adjusted for heat, which makes the light of hot tungsten 6 to 18 % too bright. Resistances of nickel, titanium, chromium and platinum are derived from their heat conduction and can be off by 40 %. Silica glass uses the heat capacity of quartz. The bench has the heat data of Westerly granite, looks grey and is black to heat.
