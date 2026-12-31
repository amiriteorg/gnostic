// Benches to start from: what is on them, what to notice, and what to try.
export const SCENES = [
  { name: 'Out of the furnace', world: `light 500 lux
ball 20 mm iron 1100 C at -26 0 skin magnetite finish matte
ball 20 mm iron 800 C at 0 0 skin magnetite finish matte
ball 20 mm iron at 26 0 finish satin`,
    text: ['Three iron balls, 20 millimetres wide. One left the furnace at 1,100 °C, one at 800 °C, one was never in it.', 'Everything warm shines. Below about 500 °C the light is infrared and nobody sees it. As iron gets hotter the light gets much stronger and moves from red towards yellow. Watch the balls cool: the glow goes out long before they are safe to touch.'],
    acts: [['Look with a heat camera', e => { e.see('heat'); }], ['A minute in ten seconds', e => { e.see('light'); e.speed(6); }], ['Cut them open', e => { e.cut(.5); }]] },
  { name: 'Who conducts best', world: `light 60 lux
rod 6 x 90 mm copper at 0 20 hold left 1000 C finish satin
rod 6 x 90 mm iron at 0 0 hold left 1000 C finish satin
rod 6 x 90 mm titanium at 0 -20 hold left 1000 C finish satin`,
    text: ['Copper, iron and titanium. The left end of each rod is kept at 1,000 °C.', 'In copper the electrons that carry current also carry heat, and hardly anything stops them. In titanium they are stopped all the time. So the glow runs far along the copper and stays at the end of the titanium.'],
    acts: [['Two minutes later', e => { e.speed(12); }], ['Look with a heat camera', e => { e.see('heat'); }], ['Touch the far ends', e => { e.probe(0, [.042, 0, .003]); }]] },
  { name: 'A wire and a current', world: `vacuum
light 60 lux
wire 0.4 x 50 mm tungsten current 11 A at 0 0 12
rod 3 x 14 mm copper at -26 0 5.5 stand
rod 3 x 14 mm copper at 26 0 5.5 stand`,
    text: ['A tungsten wire as thick as four hairs, with 11 amperes through it. This is what is inside a light bulb.', 'The current warms the wire, a warmer wire resists more, and that warms it even faster. It stops where the wire sends out as much as it takes in, near 2,000 °C. There is no air here: in air, tungsten this hot burns away.'],
    acts: [['See it start slowly', e => { e.again(); e.speed(.2); }], ['Raise it to 14 amperes', e => { e.rewrite(t => t.replace(/current \S+/, 'current 14')); }], ['Look with a heat camera', e => { e.see('heat'); }]] },
  { name: 'Where melting begins', world: `light 700 lux
cube 14 mm aluminium 600 C at -20 0 finish satin feed bottom 260 W
cube 14 mm silver 600 C at 6 0 finish satin feed bottom 260 W
cube 14 mm gold 600 C at 32 0 finish satin feed bottom 260 W`,
    text: ['Three cubes, each heated from below with 260 watts.', 'Put the thermometer on the aluminium. At 660 °C it stops, although heat keeps coming in: all of it now goes into taking the crystal apart. The same amount of heat would warm the solid metal by 350 degrees.', 'Hot aluminium does not glow here, because it reflects nine tenths of all light. What reflects well shines badly.'],
    acts: [['Take the temperature', e => { e.probe(0, [0, 0, .007]); }], ['Cut them open', e => { e.cut(.5); }], ['Look with a heat camera', e => { e.see('heat'); }]] },
  { name: 'Clear things', world: `light 900 lux
ball 22 mm silica glass at -30 0
prism 18 x 26 mm window glass at 0 -2 turn 24
disc 20 x 3 mm diamond at 26 0 stand turn 100
cube 9 mm sapphire at 14 -20 turn 24
rod 7 x 96 mm iron at 0 24 finish satin skin magnetite`,
    text: ['Silica glass, window glass, a disc of diamond and a cube of sapphire. Behind them lies an iron rod.', 'Light runs slower inside clear matter, and so it turns at the surface: by a third slower in glass, by more than half in diamond. The green of window glass is a trace of iron.', 'Clear is a matter of wavelength. In a heat camera glass is a wall, because its atoms swing at just the pace of that light and swallow it. In diamond they are too light and too tightly bound for that.'],
    acts: [['Heat the rod, look with a heat camera', e => { e.rewrite(t => t.replace(/iron( \d+ C)? at/, 'iron 300 C at')); e.see('heat'); }], ['Look with X-rays', e => { e.see('xray'); }], ['Back to light', e => { e.see('light'); }]] },
  { name: 'What is inside', world: `light 800 lux
tube 18 x 13 x 46 mm aluminium at -20 10 turn 20 finish satin
rod 7 x 30 mm tungsten at -20 10 3 turn 20
cup 24 x 24 x 1.4 mm iron at 22 8 finish satin
ring 17 x 11 x 4 mm gold at 22 8 1.5 finish polished
ball 8 mm silica at 22 8 5.6
nut 13 x 6.8 x 6.5 mm titanium at 4 -18 turn 12`,
    text: ['An aluminium tube, an iron cup and a nut. Two of them hide something.', 'X-rays are stopped by electrons close to a nucleus, and heavy atoms hold many of them there. So aluminium is nearly clear, while tungsten and gold throw deep shadows. Raise the energy and even iron begins to clear.'],
    acts: [['Look with X-rays', e => { e.see('xray'); }], ['Cut them open', e => { e.see('light'); e.cut(.45); }]] },
  { name: 'The colours of metals', world: `light 800 lux
ball 20 mm gold at -46 0 finish polished
ball 20 mm silver at -23 6 finish polished
ball 20 mm copper at 0 0 finish polished
ball 20 mm iron at 23 6 finish polished
ball 20 mm aluminium at 46 0 finish polished`,
    text: ['Gold, silver, copper, iron and aluminium, all polished the same way.', 'Most metals reflect every colour alike and look white or grey. Gold and copper swallow blue and green: light of that energy can lift their electrons from one level to another. In gold the levels lie closer than simple theory says, because its inner electrons move at half the speed of light.', 'What reflects well shines badly. Heat all five to the same temperature, and iron glows most.'],
    acts: [['Heat them to 640 °C in the dark', e => { e.rewrite(t => t.split('\n').map(l => l.startsWith('ball') ? l.replace(/( \d+ C)? at /, ' 640 C at ') : 'light 1').join('\n')); e.see('light'); }], ['Which looks hottest to a heat camera?', e => { e.see('heat'); }], ['Cold and bright again', e => { e.reset(); }]] },
];
export const THINGS = [['Ball', 'ball 16 mm copper'], ['Cube', 'cube 14 mm iron'], ['Rod', 'rod 6 x 50 mm copper'], ['Tube', 'tube 14 x 10 x 30 mm aluminium'], ['Cup', 'cup 20 x 20 x 1.5 mm silver'], ['Cone', 'cone 16 x 20 mm titanium'], ['Ring', 'ring 20 x 14 x 5 mm gold'], ['Nut', 'nut 13 x 6.8 x 6.5 mm iron'], ['Prism', 'prism 16 x 30 mm glass'], ['Lens', 'lens 24 x 20 mm silica'], ['Glass ball', 'ball 18 mm silica']];
