// Something round between two jaws that press on it from above and from below.
const vice = (what, newtons) => `light 700 lux
${what} stand turn 90 fixed at 0 0 20
block 30 x 16 x 20 mm iron fixed at 0 0 0
block 30 x 16 x 20 mm iron fixed at 0 0 80
${[[80.01, ''], [19.99, ' along 0 0 1']].flatMap(([z, way]) => [-3, 0, 3].map(y => `press ${newtons / 3} N from 0 ${y} ${z}${way}`)).join('\n')}`;
// Discs of two sizes between two walls, under a bar that presses.
const pile = newtons => `light 700 lux
block 10 x 24 x 100 mm iron fixed at -44 0
block 10 x 24 x 100 mm iron fixed at 44 0
${[[26, 22, 26], [22, 26, 22], [26, 22, 26], [22, 26, 22]].flatMap((row, i) => { let x = i % 2 ? -32.5 : -38.5; return row.map(d => { x += d + 1; return `disc ${d} x 20 mm polycarbonate stand turn 90 at ${x - d / 2 - 1} 0 ${27 * i}`; }); }).join('\n')}
block 76 x 18 x 12 mm iron at 0 0 108
press ${newtons} N from 0 0 168`;
// Benches to start from: what is on them, what to notice, and what to try. `speed` is how fast time runs at first.
export const SCENES = [
  { group: 'Heat', name: 'Out of the furnace', world: `light 500 lux
ball 20 mm iron 1100 C at -26 0 skin magnetite finish matte
ball 20 mm iron 800 C at 0 0 skin magnetite finish matte
ball 20 mm iron at 26 0 finish satin`,
    text: ['Three iron balls, 20 millimetres wide. One left the furnace at 1,100 °C, one at 800 °C, one was never in it.', 'Everything warm shines. Below about 500 °C the light is infrared and nobody sees it. As iron gets hotter the light gets much stronger and moves from red towards yellow. Watch the balls cool: the glow goes out long before they are safe to touch.'],
    acts: [['Look with a heat camera', e => { e.see('heat'); }], ['A minute in ten seconds', e => { e.see('light'); e.speed(6); }], ['Cut them open', e => { e.cut(.5); }]] },
  { group: 'Heat', name: 'Who conducts best', world: `light 60 lux
rod 6 x 90 mm copper at 0 20 hold left 1000 C finish satin
rod 6 x 90 mm iron at 0 0 hold left 1000 C finish satin
rod 6 x 90 mm titanium at 0 -20 hold left 1000 C finish satin`,
    text: ['Copper, iron and titanium. The left end of each rod is kept at 1,000 °C.', 'In copper the electrons that carry current also carry heat, and hardly anything stops them. In titanium they are stopped all the time. So the glow runs far along the copper and stays at the end of the titanium.'],
    acts: [['Two minutes later', e => { e.speed(12); }], ['Look with a heat camera', e => { e.see('heat'); }], ['Touch the far ends', e => { e.probe(0, [.042, 0, .003]); }]] },
  { group: 'Heat', name: 'The colours of hot iron', speed: 20, world: `light 900 lux
block 110 x 16 x 2.5 mm iron at 0 0 12 fixed hold left 560 C finish polished`,
    text: ['A polished strip of iron. Its left end is kept at 560 °C, and time runs twenty times as fast as it should.', 'In air, hot iron grows a film of oxide, the hotter the faster. Light comes back from the top of the film and from the metal under it, and where the two meet out of step they cancel each other. Which colour goes missing depends on how thick the film is: at 17 nanometres it is blue, and the iron looks brown. At 40 it is red, and the iron looks blue. A hair is two thousand times as thick.', 'Smiths read the heat of steel from these colours. But time counts as much: iron turns blue in about ten minutes at 300 °C, and in a day at 220 °C.'],
    acts: [['How thick is the film here?', e => { e.probe(0, [-.028, 0, .00125]); }], ['A torch on a plate', e => { e.rewrite(() => 'light 900 lux\nblock 46 x 46 x 1.5 mm iron at 0 0 14 fixed finish polished'); e.speed(4); e.use('heat'); }], ['One disc for each colour', e => { e.rewrite(() => 'light 900 lux\n' + [2, 9, 17, 28, 40, 60, 90, 130, 156].map((n, i) => `disc 13 x 2 mm iron oxide ${n} nm at ${15 * (i - 4)} 0 finish satin`).join('\n')); }], ['Without air', e => { e.reset(); e.rewrite(t => `vacuum\n${t}`); }], ['Start again', e => { e.reset(); }]] },
  { group: 'Heat', name: 'A wire and a current', world: `vacuum
light 60 lux
wire 0.4 x 50 mm tungsten current 11 A at 0 0 12 fixed
rod 3 x 14 mm copper at -26 0 5.5 stand fixed
rod 3 x 14 mm copper at 26 0 5.5 stand fixed`,
    text: ['A tungsten wire as thick as four hairs, with 11 amperes through it. This is what is inside a light bulb.', 'The current warms the wire, a warmer wire resists more, and that warms it even faster. It stops where the wire sends out as much as it takes in, near 2,000 °C. There is no air here: in air, tungsten this hot burns away.'],
    acts: [['See it start slowly', e => { e.again(); e.speed(.2); }], ['Raise it to 14 amperes', e => { e.rewrite(t => t.replace(/current \S+/, 'current 14')); }], ['Look with a heat camera', e => { e.see('heat'); }]] },
  { group: 'Heat', name: 'What it lies on', speed: 2, world: `light 60 lux
block 40 x 40 x 10 mm copper at -44 0 finish satin
cube 14 mm iron 1000 C at -44 0 10 skin magnetite finish matte
cube 14 mm iron 1000 C at 0 0 skin magnetite finish matte
cube 14 mm iron 1000 C at 44 0 14 fixed skin magnetite finish matte`,
    text: ['Three iron cubes at 1,000 °C. One lies on copper, one on the stone bench, one hangs in the air.', 'The hanging one can only shine and warm the air. The others also pass heat on through their underside, and copper carries it away faster than stone.', 'What lies on something hardly touches it: only the highest of its tiny peaks meet it, about a millionth of its underside. Nearly all the heat crosses the thin layer of air in between.'],
    acts: [['Look with a heat camera', e => { e.see('heat'); }], ['Take the temperature at its foot', e => { e.probe(2, [0, -.007, .001]); }], ['Cut them open', e => { e.cut(.5); }]] },
  { group: 'Heat', name: 'Red-hot into the tray', speed: .5, world: `light 200 lux
cup 74 x 16 x 1.5 mm titanium at 0 0 finish satin
ball 22 mm iron 1050 C at -8 2 60 skin magnetite finish matte
ball 14 mm copper at 20 -8 finish satin
ball 14 mm silica at 14 16`,
    text: ['An iron ball at 1,050 °C falls into a titanium tray, next to a ball of copper and one of glass.', 'It warms them without touching: by its light, most of it infrared, and by the air. Where it lies, its underside grows dark: there its heat drains into the tray, and from there into the stone. Cut it open to see it.', 'The glass takes in most of that infrared. The bare copper throws nearly all of it back.'],
    acts: [['Drop it again', e => { e.again(); }], ['A minute in ten seconds', e => { e.speed(6); }], ['Look with a heat camera', e => { e.see('heat'); }], ['Cut them open', e => { e.cut(.5); }]] },
  { group: 'Heat', name: 'Hot air rises', see: 'air', world: `light 700 lux
cup 64 x 70 x 1.5 mm silica 60 C at 0 0
disc 60.8 x 46 mm water 80 C at 0 0 1.6`,
    text: ['A cup of hot water, and the air over it. Air is clear, but warm air bends light a little less than cold air does. A schlieren camera shows that: light comes from behind, and where the air turns it to one side the picture gets brighter, where it turns it to the other, darker. Solid things let none through and are black.', 'Air that touches the cup or the water gets warm, and warm air is wider. At 80 °C it is a sixth lighter than in the room, and so the cold air lifts it. It does not go up in one piece: it gathers in threads, and their ends roll up where they meet air that stands still.', 'This goes on over every warm thing, all day, and nobody sees it.'],
    acts: [['Over something that glows', e => { e.reset(); e.rewrite(() => 'light 700 lux\nball 20 mm iron 700 C at 0 0 skin magnetite finish matte'); e.fit(); }], ['Under ice', e => { e.reset(); e.rewrite(() => 'light 700 lux\ncube 20 mm ice -18 C fixed at 0 0 70'); e.fit(); }], ['Behind a falling ball', e => { e.reset(); e.rewrite(() => 'light 700 lux\nball 20 mm iron 900 C at 0 0 110 skin magnetite finish matte'); e.fit(); e.speed(.1); }], ['What the eye sees', e => { e.see('light'); }], ['The cup again', e => { e.reset(); }]] },
  { group: 'Heat', name: 'Above it and beside it', see: 'air', world: `light 700 lux
ball 20 mm iron 400 C fixed at 0 0 20 skin magnetite finish matte
disc 24 x 0.5 mm iron fixed at 0 0 54 skin magnetite finish matte
disc 24 x 0.5 mm iron fixed turn 90 y at 24.25 0 18 skin magnetite finish matte`,
    text: ['A ball of iron at 400 °C, and two discs of thin, black sheet iron, both as far from it: one above it, one beside it. What the ball radiates reaches both alike. After a minute the upper one has about 100 °C nevertheless, and the other one 33.', 'The air makes the difference. It gets warm on the ball, rises, meets the upper disc from below and spreads under it. There it leaves some of its heat, and flows off around the rim. To the other disc comes air that is on its way from the room to the ball, and that is cold.', 'This is why a hand gets burnt above a candle and not beside it. Take the air away, and both discs warm up alike, to 38 °C in a minute.'],
    acts: [['Look with a heat camera', e => { e.see('heat'); }], ['How warm is the upper one?', e => { e.probe(1, [0, 0, .00025]); }], ['And the other?', e => { e.probe(2, [0, 0, .00025]); }], ['Four times as fast', e => { e.speed(4); }], ['Take the air away', e => { e.rewrite(t => `vacuum\n${t.replace(/vacuum.*\n/, '')}`); e.see('heat'); }], ['Again', e => { e.reset(); }]] },
  { group: 'Heat', name: 'Where melting begins', world: `light 700 lux
cube 12 mm aluminium 640 C at -30 0 finish satin feed bottom 200 W
cube 12 mm silver 940 C at 0 0 finish satin feed bottom 300 W
cube 12 mm gold 1040 C at 36 0 finish satin feed bottom 340 W`,
    text: ['Aluminium, silver and gold, each heated from below and just short of melting.', 'Put the thermometer on the aluminium. At 660 °C it stops, although heat keeps coming in: all of it now goes into taking the crystal apart. The same amount of heat would warm the solid metal by 350 degrees.', 'What is still solid stands on its own melt and sinks as the melt is pressed out sideways. The melt does not run away. Its surface pulls together more than ten times as hard as that of water, so it stays a thick drop.', 'Hot aluminium hardly glows, because it reflects nine tenths of all light. What reflects well shines badly.'],
    acts: [['Take the temperature', e => { e.probe(0, [0, 0, .006]); }], ['Look with a heat camera', e => { e.see('heat'); }], ['Cut them open', e => { e.cut(.5); }], ['Again', e => { e.see('light'); e.cut(0); e.again(); }]] },
  { group: 'Heat', name: 'Silver on glowing iron', world: `light 700 lux
disc 30 x 3 mm iron 900 C at 0 0 finish matte skin magnetite feed bottom 300 W
cube 8 mm silver 900 C at 0 0 3.1 finish satin`,
    text: ['A silver cube on a disc of iron. Both are at 900 °C, and the disc is heated from below.', 'Silver melts at 962 °C, iron only at 1,538 °C. First a thin film forms under the cube. Then the film bulges out on all sides, and the rest of the cube sinks into its own drop.', 'The drop is nearly as hot as the iron under it, yet it looks dark: a clean metal surface is a mirror, and a mirror sends out little light of its own. The black skin of the iron sends out a lot.'],
    acts: [['Look with a heat camera', e => { e.see('heat'); }], ['Cut it open', e => { e.cut(.5); }], ['Gold instead', e => { e.see('light'); e.cut(0); e.rewrite(t => t.replace(/900 C/g, '1000 C').replace('silver', 'gold')); }], ['Again', e => { e.see('light'); e.cut(0); e.again(); }]] },
  { group: 'Heat', name: 'In the crucible', world: `light 700 lux
cup 34 x 12 x 2 mm graphite 700 C at 0 0 finish matte feed bottom 500 W
cube 16 mm aluminium 640 C at 0 0 2 finish satin`,
    text: ['An aluminium cube in a dish of graphite, heated from below.', 'Water climbs up the side of a glass. Molten aluminium does the opposite here: its atoms hold on to each other much more than to the graphite, so the surface bends down where it meets the wall. Cut it open to see the curve.', 'The edge also clings a little to where it is. That is why it can stand higher on one side than on the other.'],
    acts: [['Cut it open', e => { e.cut(.5); }], ['Look with a heat camera', e => { e.see('heat'); }], ['Gold instead', e => { e.see('light'); e.rewrite(t => t.replace('700 C', '1040 C').replace('500 W', '700 W').replace(/aluminium \d+ C/, 'gold 1040 C')); }], ['Again', e => { e.see('light'); e.cut(0); e.again(); }]] },
  { group: 'Water', name: 'Ice on copper, ice on glass', world: `light 700 lux
block 50 x 50 x 10 mm copper at -32 0 finish satin
cube 14 mm ice -5 C at -32 0 10
block 50 x 50 x 10 mm window glass at 32 0
cube 14 mm ice -5 C at 32 0 10`,
    text: ['Two ice cubes from the freezer, one on a block of copper and one on a block of window glass. Both blocks are as warm as the room.', 'To the finger the copper would feel colder, because it carries heat away four hundred times as well as glass. It brings heat to the ice just as well. After a minute most of the cube on the copper is water, and the other has hardly begun.', 'Melting takes a lot of heat. With as much, the water from this cube could be warmed by 80 degrees. So even the block of copper, ninety times as heavy as the ice, cools by several degrees.', 'The ice lies on a film of its own water, about a seventh of a millimetre thick, and slides about on it. Its weight keeps pressing the film out, and a thin film lets more heat through. Here the film is drawn thicker than it is.'],
    acts: [['Three times as fast', e => { e.speed(3); }], ['Look with a heat camera', e => { e.see('heat'); }], ['Cut them open', e => { e.see('light'); e.cut(.5); }], ['Copper at 60 °C', e => { e.cut(0); e.rewrite(t => t.replace('copper at', 'copper 60 C at')); }], ['Start again', e => { e.see('light'); e.cut(0); e.reset(); }]] },
  { group: 'Water', name: 'The rod that breaks', world: `light 800 lux
cup 60 x 70 x 1.5 mm silica at 0 0
disc 20 x 1.6 mm gold fixed at -6 -8 1.5 finish polished
rod 6 x 90 mm copper at 8 4 3 turn 70 y finish satin
disc 56.8 x 40 mm water at 0 0 1.6`,
    text: ['A glass of water with a copper rod and a gold coin in it. The rod is straight.', 'In water light is a quarter slower than in air, and so it turns where it comes out. The eye does not know that and looks for things straight ahead. So the rod seems to break at the surface, and the coin seems to lie higher than it does. Seen from right above, water looks only three quarters as deep as it is.', 'Look at the edge of the water: there it climbs up a little. Water holds on to glass more tightly than to itself.', 'A heat camera sees neither through water nor through glass. Pour in hot water, and it shows how the glass grows warm as high as the water stands.'],
    acts: [['Take the water away', e => { e.rewrite(t => t.replace(/\n.*water.*/, '')); }], ['Pour it back', e => { e.see('light'); e.reset(); }], ['Hot water, heat camera', e => { e.see('heat'); e.rewrite(t => t.replace(/mm water.* at/, 'mm water 70 C at')); }], ['Look with X-rays', e => { e.see('xray'); }]] },
  { group: 'Water', name: 'Warm water rises', see: 'heat', cut: .5, tilt: -.15, near: .8, world: `light 700 lux
cup 64 x 70 x 1.5 mm silica at 0 0
disc 60.8 x 52 mm water at 0 0 1.6
ball 16 mm copper 90 C at 0 0 1.6`,
    text: ['A hot copper ball lies in a glass of water as warm as the room. The heat camera looks into the glass, which is cut open.', 'Water that touches the ball gets warm, grows by one or two parts in a hundred, and is now lighter than the water around it. That is enough: it rises in a thin column, two centimetres in a second, and spreads out under the surface. Cold water comes in from below and takes its place.', 'If the water stood still, heat would need half an hour for the way to the top. In the same way a radiator warms a room, and the Sun brings its heat through its outer layers.', 'The ball is the hottest thing here and still looks dark. Bare copper hardly shines, not even in infrared. The camera sees the cold room in it, like in a mirror.'],
    acts: [['Again', e => { e.again(); }], ['Ice instead', e => { e.reset(); e.rewrite(t => t.replace(/ball .*/, 'cube 20 mm ice -2 C at 0 0 54')); }], ['On the Moon', e => { e.reset(); e.rewrite(t => `gravity 1.62\n${t}`); }], ['As it was', e => { e.reset(); }]] },
  { group: 'Water', name: 'A drop of ink', tool: 'ink', tilt: -.05, world: `light 900 lux
cup 42 x 86 x 1.2 mm silica at 0 0
disc 39.4 x 72 mm water at 0 0 1.3
ink 6 mm 500 mg/L at 0 0 69`,
    text: ['A glass of still water, and in it a drop of ink, 6 millimetres wide. The ink is water too, with a little methylene blue: half a gram in a litre.', 'That makes the drop heavier by two parts in ten thousand, and so it sinks. The water in its way moves aside and closes again behind it. This rolls up the edge of the drop, until it is a ring that turns around itself, with a thread of ink behind it.', 'Nobody drew that shape. The card works out how the water flows, and the ink goes where the water goes.', 'Warm water is never still. What cools at its surface sinks, and takes the ink along.'],
    acts: [['Again', e => { e.again(); }], ['Four times as strong', e => { e.rewrite(t => t.replace(/500 mg/g, '2000 mg')); }], ['In warm water', e => { e.reset(); e.rewrite(t => t.replace('silica', 'silica 45 C').replace('water', 'water 45 C')); }], ['Two drops', e => { e.reset(); e.rewrite(t => t.replace(/ink.*/, 'ink 6 mm 500 mg/L at -5 0 69\nink 6 mm 500 mg/L at 5 0 69')); }], ['As it was', e => { e.reset(); }]] },
  { group: 'Water', name: 'A drop is a lens', speed: .1, tilt: .5, world: `light 900 lux
${Array.from({ length: 15 }, (_, i) => `rod 0.3 x 22 mm copper at 0 ${(1.2 * (i - 7)).toFixed(1)} finish satin`).join('\n')}
block 24 x 24 x 1 mm silica fixed at 0 0 0.3
ball 4 mm water at 0 0 9`,
    text: ['A drop of water falls onto a thin sheet of glass. Time runs at a tenth of its speed. Under the glass lie copper wires, each three times as thick as a hair.', 'On the glass the drop flattens, springs back and settles as a round cap. Its surface pulls together like a stretched skin and gives it that shape. Light turns where it goes through a curved surface, and so the drop is a lens: seen through it, the wires are thicker and farther apart.', 'A bigger drop is a weaker lens: its surface bends less, and its own weight presses it flat.'],
    acts: [['Again', e => { e.speed(.1); e.again(); }], ['A bigger drop', e => { e.speed(.1); e.rewrite(t => t.replace(/ball .*/, 'ball 6 mm water at 0 0 9')); }], ['The same drop on the Moon', e => { e.speed(.1); e.rewrite(t => `gravity 1.62\n${t.replace(/gravity.*\n/, '').replace(/ball .*/, 'ball 6 mm water at 0 0 9')}`); }], ['As it was', e => { e.speed(.1); e.reset(); }]] },
  { group: 'Water', name: 'Where the ice goes', see: 'heat', cut: .5, tilt: -.15, near: .8, speed: 4, world: `light 700 lux
cup 64 x 70 x 1.5 mm silica at 0 0
disc 60.8 x 46 mm water 25 C at 0 0 1.6
cube 16 mm ice -5 C at 0 0 52`,
    text: ['An ice cube falls into a glass of lukewarm water. The heat camera looks into the glass, which is cut open. Time runs four times as fast as it should.', 'Water that touches the ice gets cold and heavy. It runs down in a thin stream and spreads out on the floor of the glass. Warm water comes in from the sides, and gives the ice its heat in turn. That is why ice goes so much faster in water than in air.', 'The level stays where it is. Floating ice makes as much water move aside as it weighs itself, and just that much is left of it in the end.', 'At 4 °C water is heaviest. Around ice in water that cold, what has just melted is the lightest there is. It rises and lies on top like a lid, and the ice lasts far longer.', 'Blue ice shows the same to your eyes: its dye goes where the cold water goes.'],
    acts: [['Look with your eyes', e => { e.see('light'); e.cut(0); e.tilt(.1); }], ['Blue ice', e => { e.reset(); e.see('light'); e.cut(0); e.tilt(.1); e.speed(2); e.rewrite(t => t.replace('ice -5 C', 'ice -5 C dyed 150')); }], ['Heat camera, cut open', e => { e.see('heat'); e.cut(.5); e.tilt(-.15); }], ['Hot water, 60 °C', e => { e.reset(); e.rewrite(t => t.replace('water 25 C', 'water 60 C')); }], ['Water at 4 °C', e => { e.reset(); e.rewrite(t => `room 4 C\n${t.replace('water 25 C', 'water 4 C')}`); }], ['Start again', e => { e.reset(); }]] },
  { group: 'Water', name: 'What sinks, what floats', speed: .5, tilt: .22, near: .74, world: `light 900 lux
cup 90 x 62 x 2 mm silica at 0 0
disc 85.8 x 46 mm water at 0 0 2.1
cube 22 mm ice -5 C at 16 12 66 turn 20
cube 22 mm ice -5 C at 14 -18 92 turn 50
ball 16 mm copper at -22 -4 84 finish polished`,
    text: ['Two ice cubes and a copper ball fall into a glass of water.', 'Water pushes up on everything in it, exactly as hard as the water weighs that had to make room. Copper weighs nine times as much and sinks. Ice weighs a little less than water, so it floats, with 92 parts of 100 below the surface. On the Moon both weigh a sixth, and it floats just as deep.', 'Nearly everything else is heavier as a solid and sinks in its own melt.', 'Under water the ice is hard to see, because light runs almost equally fast in both.'],
    acts: [['Again', e => { e.again(); }], ['Take the ball out', e => { e.use('move'); }], ['On the Moon', e => { e.rewrite(t => `gravity 1.62\n${t.replace(/gravity.*\n/, '')}`); }], ['As it was', e => { e.reset(); }]] },
  { group: 'Water', name: 'The race to the bottom', speed: .15, near: .8, world: `light 900 lux
cup 64 x 130 x 2 mm silica at 0 0
disc 59.8 x 108 mm water at 0 0 2.1
ball 8 mm aluminium at -20 0 122 finish polished
ball 8 mm titanium at -7 0 122 finish polished
ball 8 mm copper at 7 0 122 finish polished
ball 8 mm gold at 20 0 122 finish polished`,
    text: ['Aluminium, titanium, copper and gold: four balls, 8 millimetres wide, are let go right above the water. Time runs at a seventh of its speed.', 'In an empty glass all four land together. Water carries part of their weight, more than a third for the aluminium and a twentieth for the gold. And they have to push it aside, which is harder the faster they fall. The light balls soon stop getting faster. Gold is still speeding up when it lands.', 'Size counts too: a ball twice as wide weighs eight times as much, but pushes only four times as much water aside.'],
    acts: [['Again', e => { e.again(); }], ['Take the water away', e => { e.rewrite(t => t.replace(/\n.*water.*/, '')); }], ['One metal, four sizes', e => { e.reset(); e.rewrite(t => t.split('\n').slice(0, 3).join('\n') + [[4, -23], [6, -13], [9, 0], [13, 17]].map(([d, x]) => `\nball ${d} mm copper at ${x} 0 ${126 - d / 2} finish polished`).join('')); }], ['As it was', e => { e.reset(); }]] },
  { group: 'Water', name: 'A coin falls in', speed: .1, near: .8, world: `light 900 lux
cup 90 x 56 x 2 mm silica at 0 0
disc 85.8 x 40 mm water at 0 0 2.1
disc 24 x 2 mm gold at 0 0 105 turn 25 x finish polished`,
    text: ['A gold coin falls into a glass of water, nearly flat. Time runs at a tenth of its speed.', 'It pushes the water aside faster than it can close again, and leaves a hole behind it. Then water runs in from all sides, meets in the middle and has nowhere to go but up. It shoots out as a thin jet, higher than the rim of the glass.', 'How long the hole stays open depends on the size of the coin and on gravity, not on how fast it falls. Edge first, the coin leaves hardly any.'],
    acts: [['Again', e => { e.again(); }], ['Edge first', e => { e.reset(); e.rewrite(t => t.replace('turn 25 x', 'turn 90 x')); }], ['A coin of aluminium', e => { e.reset(); e.rewrite(t => t.replace(' gold ', ' aluminium ')); }], ['On the Moon', e => { e.reset(); e.rewrite(t => `gravity 1.62\n${t}`); }], ['As it was', e => { e.reset(); }]] },
  { group: 'Light', name: 'Clear things', world: `light 900 lux
ball 22 mm silica glass at -30 0
prism 18 x 26 mm window glass at 0 -2 turn 24
disc 20 x 3 mm diamond at 26 0 stand turn 100
cube 9 mm sapphire at 14 -20 turn 24
rod 7 x 96 mm iron at 0 24 finish satin skin magnetite`,
    text: ['Silica glass, window glass, a disc of diamond and a cube of sapphire. Behind them lies an iron rod.', 'Light runs slower inside clear matter, and so it turns at the surface: by a third slower in glass, by more than half in diamond. The green of window glass is a trace of iron.', 'Clear is a matter of wavelength. In a heat camera glass is a wall, because its atoms swing at just the pace of that light and swallow it. In diamond they are too light and too tightly bound for that.'],
    acts: [['Heat the rod, look with a heat camera', e => { e.rewrite(t => t.replace(/iron( \d+ C)? at/, 'iron 300 C at')); e.see('heat'); }], ['Look with X-rays', e => { e.see('xray'); }], ['Back to light', e => { e.see('light'); }]] },
  { group: 'Light', name: 'What is inside', world: `light 800 lux
tube 18 x 13 x 46 mm aluminium at -20 10 turn 20 finish satin
rod 7 x 30 mm tungsten at -20 10 3 turn 20
cup 24 x 24 x 1.4 mm iron at 22 8 finish satin
ring 17 x 11 x 4 mm gold at 22 8 1.5 finish polished
ball 8 mm silica at 22 8 5.6
nut 13 x 6.8 x 6.5 mm titanium at 4 -18 turn 12`,
    text: ['An aluminium tube, an iron cup and a nut. Two of them hide something.', 'X-rays are stopped by electrons close to a nucleus, and heavy atoms hold many of them there. So aluminium is nearly clear, while tungsten and gold throw deep shadows. Raise the energy and even iron begins to clear.'],
    acts: [['Look with X-rays', e => { e.see('xray'); }], ['Cut them open', e => { e.see('light'); e.cut(.45); }]] },
  { group: 'Light', name: 'The colours of metals', world: `light 800 lux
ball 20 mm gold at -46 0 finish polished
ball 20 mm silver at -23 6 finish polished
ball 20 mm copper at 0 0 finish polished
ball 20 mm iron at 23 6 finish polished
ball 20 mm aluminium at 46 0 finish polished`,
    text: ['Gold, silver, copper, iron and aluminium, all polished the same way.', 'Most metals reflect every colour alike and look white or grey. Gold and copper swallow blue and green: light of that energy can lift their electrons from one level to another. In gold the levels lie closer than simple theory says, because its inner electrons move at half the speed of light.', 'What reflects well shines badly. Heat all five to the same temperature, and iron glows most.'],
    acts: [['Heat them to 640 °C in the dark', e => { e.rewrite(t => t.split('\n').map(l => l.startsWith('ball') ? l.replace(/( \d+ C)? at /, ' 640 C at ') : 'light 1').join('\n')); e.see('light'); }], ['Which looks hottest to a heat camera?', e => { e.see('heat'); }], ['Cold and bright again', e => { e.reset(); }]] },
  { group: 'Sunlight', name: 'What is in white light', round: .9, tilt: .1, world: `light 150 lux
sun 1.2 x 20 mm from -84 -31 10.5 to -10 0 3.5
prism 30 x 24 mm polycarbonate fixed at 0 0 stand turn 30`,
    text: ['Sunlight comes through a slit just over a millimetre wide and meets a prism of clear plastic. Behind it lie all the colours of the rainbow.', 'The prism does not dye the light. White sunlight is all of these colours at once, and each of them runs at a speed of its own inside the plastic: blue a little slower than red. So blue turns a little more where it goes in, and again where it comes out.', 'Isaac Newton saw this in a dark room in 1666 and asked what nobody had asked before: can one colour be split further? It cannot. And put together again, all of them are white. Try both below.', 'Turn the prism yourself: take the hand, hold the prism and scroll. As it stands, light runs as steeply through both sides and is turned the least: whichever way you go, the colours swing out to the same side. Go too far one way and they are gone. Then the inside of the plastic has become a mirror.'],
    acts: [['Join the colours again with a rod of glass', e => { e.reset(); e.rewrite(t => `${t}\nrod 32 x 24 mm silica fixed at 57 -19.6 stand`); e.fit(); }], ['Let only green through, to a second prism', e => { e.reset(); e.rewrite(t => `${t.replace(/sun.*/, 'sun 0.5 x 20 mm from -28.5 -7.7 5.25 to -10 0 3.5')}\nblock 20 x 3 x 24 mm iron fixed at 87.4 -22.8 turn 66.3 finish matte\nblock 20 x 3 x 24 mm iron fixed at 79.2 -41.7 turn 66.3 finish matte\nprism 30 x 24 mm polycarbonate fixed at 111.3 -48.7 stand turn -16.4`); e.fit(); }], ['Window glass instead', e => { e.reset(); e.rewrite(t => t.replace('polycarbonate', 'window glass')); }], ['Mist in the air', e => { e.rewrite(t => `${t.replace(/\nmist.*/, '')}\nmist 3`); }], ['Turn the prism', e => { e.use('move'); }], ['Start again', e => { e.reset(); }]] },
  { group: 'Sunlight', name: 'A rainbow on marble', round: -.89, tilt: -.08, near: .78, world: `light 4000 lux
sun 1 x 28 mm from -84 -31 16.5 to -10 0 14.5
prism 30 x 32 mm polycarbonate fixed at 0 0 stand turn 30
block 6 x 48 x 36 mm marble fixed at 107.2 -41.6 turn -18.2`,
    text: ['Sunlight from a narrow slit goes through a prism, and a slab of white marble catches the colours.', 'Newton let them fall on the wall of his room, almost seven metres from the prism. He had expected a round patch, like the hole in his shutter, and found a stripe five times as long as it was wide. That was how he noticed that every colour is turned by an amount of its own.', 'Why marble? It has hardly any colour itself. Light goes in, loses its way among countless small crystals and comes out again on all sides, red as well as blue. So it shows what falls on it, wherever you stand. A mirror would send all of it in one direction, and from here you would see none.'],
    acts: [['A mirror instead of marble', e => { e.reset(); e.rewrite(t => t.replace(/marble.*/, 'silver fixed at 107.2 -41.6 turn -18.2 finish mirror')); }], ['Hold balls of marble in the light', e => { e.reset(); e.rewrite(t => `${t.split('\n').slice(0, 3).join('\n')}\nball 30 mm marble fixed at 92 -34\nball 30 mm marble fixed at 120 -46`); }], ['Take the prism away', e => { e.reset(); e.rewrite(t => `${t.replace(/\nprism.*/, '').replace(/block.*/, 'block 6 x 48 x 36 mm marble fixed at 90 42 turn 22.7')}`); e.fit(); }], ['Move the slab yourself', e => { e.use('move'); }], ['Start again', e => { e.reset(); }]] },
  { group: 'Sunlight', name: 'Where the rainbow comes from', tilt: .3, world: `light 20 lux
sun 20 x 30 mm from -110 -12 17 to 0 -12 5
cup 42 x 40 x 1 mm silica at 0 0
disc 39.4 x 34 mm water at 0 0 1.1`,
    text: ['A round glass of water is a very large raindrop, as far as light is concerned. Sunlight comes in from the left and meets only its near half.', 'Most of it goes through and gathers behind the glass. But a little is thrown back by the far wall, as from a window at night, and comes out towards the Sun again. Whatever way it takes, it is never turned by more than 42 degrees from straight back. At that edge the light piles up, and because every colour has an edge of its own, the edge is coloured: that faint stripe is a rainbow.', 'In the sky every drop sends its stripe to somebody else. You see red from the drops that stand 42 degrees from the shadow of your own head, and violet from those at 40. That is why the bow is round, why it is red outside, and why nobody else sees the same one.', 'Shortly after 1300 Theodoric of Freiberg and Kamal al-Din al-Farisi found this out, a continent apart, each with a glass globe full of water.'],
    acts: [['Let the light in on the other side too', e => { e.reset(); e.rewrite(t => t.replace(/sun.*/, 'sun 44 x 30 mm from -110 0 17 to 0 0 5')); }], ['Pour the water away', e => { e.reset(); e.rewrite(t => t.replace(/\n.*water.*/, '')); }], ['Solid glass instead', e => { e.reset(); e.rewrite(t => `${t.split('\n').slice(0, 2).join('\n')}\nrod 42 x 40 mm silica at 0 0 stand`); }], ['Start again', e => { e.reset(); }]] },
  { group: 'Sunlight', name: 'How a lens gathers light', tilt: .2, world: `light 15 lux
mist 3
sun 2 x 24 mm from -110 0 24 to 0 0 19 slits 5 every 7
lens 40 x 50 mm silica fixed at 0 0 turn 90`,
    text: ['Five sheets of sunlight go through a lens. Mist in the air lets you see them on their way, and takes a little of them with every centimetre.', 'At every surface light turns towards the thicker part of the glass, and the farther from the middle it comes in, the more the glass leans and the more it turns. So everything that came in side by side meets in one place, 54 millimetres behind the lens.', 'That place is no point. The Sun is a disc, and what stands there is its picture, half a millimetre wide and upside down. Every camera works that way, and so does your eye.', 'Look at the edges of the stripes on the bench: one side is blue, the other orange. Blue turns more, so it meets a little earlier. Newton thought that no lens could ever do without these edges, and built his telescope with a mirror.'],
    acts: [['Make a telescope with a second lens', e => { e.reset(); e.rewrite(t => `${t}\nlens 24 x 25 mm silica fixed at 81 0 3.2 turn 90`); }], ['A fatter lens', e => { e.reset(); e.rewrite(t => t.replace('40 x 50', '40 x 28')); }], ['A ball of glass', e => { e.reset(); e.rewrite(t => t.replace(/lens.*/, 'ball 38 mm silica fixed at 0 0')); }], ['Clear air', e => { e.reset(); e.rewrite(t => t.replace(/\nmist.*/, '')); }], ['Move it yourself', e => { e.use('move'); }], ['Start again', e => { e.reset(); }]] },
  { group: 'Sunlight', name: 'A burning glass', tilt: -.2, near: .2, aim: [0, 0, 13], world: `light 4 lux
mist 0.4
sun 66 mm from 0 0 210 to 0 0 10
lens 70 x 130 mm silica fixed at 0 0 140 turn 90 x
rod 1 x 9 mm silica fixed at 0 0 stand
ball 2.5 mm iron fixed at 0 0 9 skin magnetite`,
    text: ['A lens as wide as the palm of a hand hangs in the sun, 13 centimetres above a bead of black iron. The bead is two and a half millimetres across and stands on a thin rod of glass.', 'Sunlight brings about 3 watts to the lens, as much as a small lamp uses. Spread over your palm that is pleasantly warm. Here almost two thirds of it end up in one little bead. Within a minute the iron is above 700 °C, and it stays there: now it gives off as much heat as comes in.', 'It already glows red, but next to sunlight that bright nobody can see it. Close the shutter.', 'In October 1774 Antoine Lavoisier and others in Paris worked with a lens 1.3 metres wide, two shells of glass filled with alcohol. It melted a copper coin in half a minute. Platinum did not even go soft.'],
    acts: [['Close the shutter', e => { e.shut(true); }], ['Open it again', e => { e.shut(false); }], ['How hot is the bead?', e => { e.probe(5, [0, 0, .00125]); }], ['A bead of gold instead', e => { e.reset(); e.rewrite(t => t.replace('iron fixed at 0 0 9 skin magnetite', 'gold fixed at 0 0 9 finish mirror')); }], ['Hang the lens a centimetre lower', e => { e.reset(); e.rewrite(t => t.replace('0 0 140', '0 0 130')); }], ['See the whole lens', e => { e.fit(); e.tilt(-.2); }], ['Start again', e => { e.reset(); }]] },
  { group: 'Sunlight', name: 'The light nobody sees', round: -1.64, tilt: -.2, near: .28, aim: [186, -72, 14], speed: 5, world: `light 300 lux
sun 3 x 20 mm from -84 -31 18.5 to -10 0 17
prism 30 x 32 mm polycarbonate fixed at 0 0 stand turn 30
block 1 x 80 x 14 mm marble fixed at 186.4 -72.4 14 turn -21.2
block 0.3 x 80 x 14 mm polycarbonate fixed at 186.4 -72.4 0 turn -21.2 skin magnetite finish matte`,
    text: ['A prism spreads sunlight into its colours. They fall on two strips, one above the other: white marble, which shows them, and a thin black one, which swallows them all and gets warm.', 'Where does it get warmest? Look with the heat camera, and compare the place with the colours above it. It is not in the yellow, where the light looks brightest. It is at the very end of the red and beyond, where you see nothing at all.', 'William Herschel found this in 1800, with a prism and a few thermometers. He had put one of them just outside the red, only to compare, and it rose more than those in the light. So the Sun sends something that is bent by glass like light, and warms like light, and that no eye can see. Today it is called infrared. Almost half of the warmth of sunlight is of that kind.', 'The prism crowds these rays closely together behind the red, while it spreads the blue ones far apart. That makes the difference even larger.'],
    acts: [['Look with the heat camera', e => { e.see('heat'); }], ['Back to the colours', e => { e.see('light'); }], ['See the prism too', e => { e.fit(); }], ['Start again', e => { e.reset(); }]] },
  { group: 'Sunlight', name: 'Black and bright in the sun', speed: 60, tilt: .15, near: .8, world: `light 400 lux
sun 150 x 60 mm from -60 -90 190 to 0 0 4
block 20 x 30 x 3 mm iron at -48 0 2 fixed skin magnetite finish matte
block 20 x 30 x 3 mm iron at -24 0 2 fixed finish polished
block 20 x 30 x 3 mm gold at 0 0 2 fixed finish polished
block 20 x 30 x 3 mm marble at 24 0 2 fixed
block 20 x 30 x 3 mm glass at 48 0 2 fixed finish polished`,
    text: ['Five plates in the same sunlight: black iron, polished iron, gold, white marble and window glass. Time runs up to sixty times as fast as it should.', 'Black iron takes up four fifths of the light and gets hottest, of course. But the polished one is hardly any cooler, though it takes only two thirds as much. Anything warm gives off heat as invisible light, and a polished metal is as bad at that as it is good at throwing light back. What gets in stays in. That is one reason why a bare steel tool left in the sun can burn your fingers.', 'Marble is the other way round: it throws most of the sunlight back, and gives off its own heat as well as black paint does.', 'Look with the heat camera and do not believe it. The metals look cold there, because in a mirror you see the cool room. Put the thermometer on them instead.'],
    acts: [['Look with the heat camera', e => { e.see('heat'); }], ['Thermometer on the polished iron', e => { e.probe(1, [0, 0, .0015]); }], ['Thermometer on the black iron', e => { e.probe(0, [0, 0, .0015]); }], ['Close the shutter', e => { e.shut(true); }], ['Start again', e => { e.reset(); }]] },
  { group: 'Sunlight', name: 'The curve in a ring', near: .8, tilt: .5, world: `light 400 lux
sun 40 mm from -60 0 60 to 0 0 2
ring 21 x 18 x 5 mm gold at 0 0 finish polished`,
    text: ['A gold ring lies in the sun, and inside it shines a curve with a sharp point. You can see the same in a cup of coffee.', 'Nobody drew that curve. Every bit of light is thrown back once by the wall, straight ahead, and no single way is curved. But neighbouring ways cross each other, and where they do so most closely it gets bright. Such a curve is called a caustic, from the Greek word for burning.', 'In a round ring the point lies halfway between the middle and the wall, for a wedding ring as for a well. Christiaan Huygens worked out its shape in the 17th century.', 'Around the ring the bench is golden: outside, the ring throws light away instead of gathering it, and gold keeps part of the blue.'],
    acts: [['Put it on white marble', e => { e.reset(); e.rewrite(() => 'light 2500 lux\nsun 40 x 12 mm from -60 0 33 to 0 0 13\nblock 64 x 64 x 10 mm marble fixed at 4 0\nring 21 x 18 x 5 mm gold at 0 0 10 finish polished'); e.fit(); }],['A ring of silver', e => { e.reset(); e.rewrite(t => t.replace('gold', 'silver')); }], ['A low evening sun', e => { e.reset(); e.rewrite(t => t.replace(/sun.*/, 'sun 40 x 16 mm from -80 0 26 to 0 0 2')); }], ['A satin finish', e => { e.reset(); e.rewrite(t => t.replace('polished', 'satin')); }], ['Carry it about', e => { e.use('move'); }], ['Start again', e => { e.reset(); }]] },
  { group: 'Sunlight', name: 'A glass in the evening sun', tilt: .1, world: `light 200 lux
sun 64 x 30 mm from -110 20 62 to 0 0 18
cup 50 x 62 x 1.3 mm silica at 0 0
disc 47.3 x 50 mm water at 0 0 1.4`,
    text: ['A glass of water stands in the light of a window. It throws no shadow as a stone would: it only puts the light somewhere else.', 'Water in a round glass is a lens. What falls on its whole width is led into a narrow wedge of light behind it, many times as bright as the sunlight around it. To the left and right of that it is dark, for that is where the light was taken from.', 'In front of the glass lie two short rainbows. They come from light that the far side of the glass has thrown back.', 'Not one of these shapes was painted. For every picture some hundred thousand specks of sunlight are sent through the glass, one colour each, and counted where they land.'],
    acts: [['Pour the water away', e => { e.reset(); e.rewrite(t => t.replace(/\n.*water.*/, '')); }], ['Water dyed blue', e => { e.reset(); e.rewrite(t => t.replace('mm water', 'mm water dyed 5')); }], ['A straw of copper in it', e => { e.reset(); e.rewrite(t => `${t}\nrod 4 x 80 mm copper at 8 4 3 turn 70 y finish satin`); }], ['Higher sun', e => { e.reset(); e.rewrite(t => t.replace(/sun.*/, 'sun 80 mm from -90 16 130 to 0 0 18')); }], ['Carry it about', e => { e.use('move'); }], ['Start again', e => { e.reset(); }]] },
  { group: 'Stress', name: 'Where a beam bends', see: 'stress', face: true, near: .9, world: `light 700 lux
block 120 x 10 x 10 mm polycarbonate at 0 0 20
block 8 x 30 x 20 mm iron fixed at -50 0
block 8 x 30 x 20 mm iron fixed at 50 0
cube 36 mm tungsten at 0 0 30`,
    text: ['A beam of clear plastic on two iron feet. The cube of tungsten on it weighs 900 grams. In ordinary light nothing seems to happen.', 'This view shows what happens inside. When something clear is pushed or pulled, light that swings along the push goes through it at another speed than light that swings across. Two filters turn that difference into colour: black where there is none, then white, yellow, purple, blue, green, and round again.', 'The upper half of the beam is squeezed, the lower half is stretched. Along the dark line in the middle it is neither. What lies there hardly helps to carry, so builders leave most of it out: that is the shape of a steel girder. And a beam twice as high is strained a quarter as much.'],
    acts: [['Look in ordinary light', e => { e.see('light'); }], ['Back to the stress', e => { e.see('stress'); }], ['Make the beam twice as high', e => { e.rewrite(t => t.replace('120 x 10 x 10', '120 x 10 x 20').replace(/0 0 30$/m, '0 0 40').replace('0 0 80', '0 0 90')); }], ['Push on top with 20 newtons', e => { e.rewrite(t => t + '\npress 20 N from 0 0 80'); }], ['Take the weight away', e => { e.rewrite(t => t.split('\n').filter(l => !l.startsWith('cube')).join('\n')); }], ['Press on it yourself', e => { e.use('press'); }], ['Start again', e => { e.reset(); }]] },
  { group: 'Stress', name: 'In the vice', see: 'stress', face: true, near: .8, world: vice('disc 60 x 8 mm polycarbonate', 600),
    text: ['A disc of clear plastic between two iron jaws. They press with 600 newtons, about what a grown person weighs.', 'Every band of colour joins places with the same stress. They crowd together where the jaws touch, because there all of the force goes through a narrow strip.', 'In the middle something odd happens: the disc is pulled apart sideways, though nothing pulls at it. Concrete is tested in just this way. It bears being pushed far better than being pulled, so a cylinder of it is pressed from two sides until it splits.'],
    acts: [['A tenth of the force', e => { e.rewrite(() => vice('disc 60 x 8 mm polycarbonate', 60)); }], ['Drill a hole', e => { e.rewrite(() => vice('ring 60 x 24 x 8 mm polycarbonate', 180)); }], ['Make it of glass', e => { e.rewrite(() => vice('disc 60 x 8 mm glass', 600)); }], ['How hard is it pulled in the middle?', e => { e.reset(); e.probe(0, [0, 0, .004]); }], ['Start again', e => { e.reset(); }]] },
  { group: 'Stress', name: 'Who carries the load', see: 'stress', face: true, near: .84, world: pile(100),
    text: ['Twelve discs of clear plastic in a box, pressed from above with 100 newtons. Does each of them carry its share?', 'No. The force runs from disc to disc in a few chains, and right beside them lie discs that carry next to nothing. Press harder, and the same chains carry more. A little push to one disc, and others take over.', 'Sand, grain and snow do the same. So a silo can burst in one place while the wall beside it bears little, and a slope can hold for years and then slide. Physicists study it with discs like these, in this very light (Majmudar and Behringer, 2005).'],
    acts: [['Press five times as hard', e => { e.rewrite(() => pile(500)); }], ['Take one disc out', e => { e.rewrite(t => t.split('\n').filter((l, i) => i !== 7).join('\n')); }], ['Who carries next to nothing?', e => { e.use('look'); }], ['Look in ordinary light', e => { e.see('light'); }], ['Start again', e => { e.reset(); }]] },
  { group: 'Stress', name: 'Why glass cracks', see: 'stress', face: true, near: .8, speed: 2, world: `light 700 lux
cube 24 mm glass at -24 0
cube 24 mm silica at 24 0
cube 14 mm iron 700 C at -24 0 24 skin magnetite finish matte
cube 14 mm iron 700 C at 24 0 24 skin magnetite finish matte`,
    text: ['Two clear cubes, and on each of them a piece of iron at 700 °C. On the left is window glass, on the right silica glass, melted from pure quartz.', 'What gets hot wants to grow. The cold glass around it does not let it, and so the one is squeezed and the other pulled. Window glass grows by 8 millionths for every degree, silica glass by half a millionth. That is why the right one stays nearly dark.', 'Glass bears being pushed, but not being pulled. Soon the left cube is pulled harder than it can bear. A real one would crack; on this bench nothing breaks.'],
    acts: [['Look with a heat camera', e => { e.see('heat'); }], ['Back to the stress', e => { e.see('stress'); }], ['Point a torch at a pane', e => { e.rewrite(() => 'light 700 lux\nblock 60 x 6 x 40 mm glass at 0 0'); e.speed(1); e.see('stress'); e.use('heat'); }], ['The same with silica glass', e => { e.rewrite(() => 'light 700 lux\nblock 60 x 6 x 40 mm silica at 0 0'); e.speed(1); e.see('stress'); e.use('heat'); }], ['Start again', e => { e.reset(); }]] },
  { group: 'Motion', name: 'What bounces', speed: .15, world: `light 800 lux
ball 14 mm gold at -52 0 100 finish polished
ball 14 mm copper at -26 0 100 finish polished
ball 14 mm iron at 0 0 100 finish polished
ball 14 mm silica at 26 0 100
ball 14 mm sapphire at 52 0 100 finish polished`,
    text: ['Five balls, 14 millimetres wide, fall from ten centimetres onto stone.', 'For about a ten-thousandth of a second ball and bench press each other flat, like two springs. If nothing gives way for good, almost all of the speed comes back. Gold is soft: it takes a lasting dent, and the dent keeps the energy. So the hardest things here bounce highest.', 'Nobody told the balls how high to jump. It follows from how stiff and how hard each material is.'],
    acts: [['Again', e => { e.again(); }], ['On the Moon', e => { e.speed(.4); e.rewrite(t => `gravity 1.62\n${t.replace(/gravity.*\n/, '')}`); }], ['Iron, cold and red hot', e => { e.speed(.15); e.rewrite(() => 'light 300 lux\n' + [[-26, 20], [0, 600], [26, 1100]].map(([x, k]) => `ball 14 mm iron ${k} C at ${x} 0 100 finish satin`).join('\n')); }]] },
  { group: 'Motion', name: 'A race down a slope', speed: .3, world: `light 700 lux
block 220 x 136 x 8 mm graphite fixed turn 12 y finish matte
block 8 x 136 x 20 mm graphite fixed at 130 0 finish matte
ball 20 mm iron at -89.04 -52 50.07 finish polished
ball 12 mm gold at -89.87 -28 50.16 finish polished
rod 16 x 22 mm aluminium at -89.45 -2 50.11 turn 90 finish satin
tube 16 x 13 x 22 mm copper at -89.45 28 50.11 turn 90 finish satin
cube 14 mm iron at -89.66 54 48.83 turn 12 y finish satin`,
    text: ['Two balls, a rod, a tube and a cube start together. Which one reaches the end first?', 'Without rolling they would all be equally fast, light or heavy. But what rolls must also turn, and that costs part of the speed. A ball holds most of its matter near the middle and turns easily, so it wins, large or small, iron or gold. The tube carries everything at its rim and comes last.', 'The cube does not even start: at this slope friction holds it.'],
    acts: [['Again', e => { e.again(); }], ['Take the friction away', e => { e.rewrite(t => `friction 0\n${t.replace(/friction.*\n/, '')}`); }], ['Give it back', e => { e.reset(); }]] },
  { group: 'Motion', name: 'Into the tray', speed: .4, world: `light 800 lux
cup 100 x 24 x 2 mm aluminium at 0 0 finish satin
ball 14 mm copper at -24 10 40 finish polished
rod 6 x 40 mm tungsten at 14 -14 42 turn 40 y
cube 12 mm iron at 8 22 50 turn 30 turn 20 x
nut 13 x 6.8 x 6.5 mm titanium at -20 -20 58 turn 40 x
ring 20 x 14 x 5 mm gold at 22 12 72 turn 60 x finish polished
ball 12 mm silica at -4 -2 66
cone 14 x 18 mm silver at 14 -16 88 turn 100 x
tube 12 x 9 x 26 mm copper at -16 14 82 turn 50 y
disc 18 x 3 mm nickel at 6 4 100 turn 35 x
prism 12 x 20 mm glass at -10 -14 108 turn 50 y`,
    text: ['Ten things fall into an aluminium tray, one after another.', 'Every edge, corner and round side meets the others exactly where it is, with its own weight, its own friction and its own bounce. The tungsten rod is thin, but it pushes others aside: it is more than twice as dense as iron.', 'Take one out: choose Move, drag it, scroll to lift it, and let go.'],
    acts: [['Again', e => { e.again(); }], ['Look with X-rays', e => { e.see('xray'); }], ['Pick something up', e => { e.see('light'); e.speed(1); e.use('move'); }]] },
  { group: 'Motion', name: 'A spinning coin', speed: 1, world: `light 700 lux
disc 40 x 2.5 mm nickel turn 60 x spinning 3 z finish polished`,
    text: ['A coin that rolls around on its own edge.', 'As it sinks, the place where it touches the bench runs around faster and faster, while the picture on the coin would turn ever more slowly.', 'It does not simply fall over, because it rolls: how far it leans and how fast it runs belong together. So it only sinks as fast as friction takes its energy away. A real coin stops sooner, since it also loses energy to the air and to its milled edge. Both are missing here.'],
    acts: [['Again', e => { e.again(); }], ['Slowly', e => { e.speed(.1); }]] },
  { group: 'Motion', name: 'The block that flips', speed: .5, world: `floating
light 700 lux
block 12 x 34 x 60 mm titanium spinning 1.2 y spinning 0.01 x finish satin`,
    text: ['A titanium block floats without weight and spins around its middle axis. Nothing touches it, and still it turns over again and again.', 'Around its longest and its shortest axis a body spins steadily. Around the one in between, every small error grows until the block has turned over, and then it grows back. Cosmonaut Vladimir Dzhanibekov saw a wing nut do this on a space station in 1985.', 'No energy is spent. Its spin as a whole, how much and in which direction, stays the same all the time.'],
    acts: [['Around the long axis', e => { e.rewrite(t => t.replace(/spinning.*x/, 'spinning 1.2 z spinning 0.01 x')); }], ['Around the short axis', e => { e.rewrite(t => t.replace(/spinning.*x/, 'spinning 1.2 x spinning 0.01 x')); }], ['Around the middle one', e => { e.reset(); }]] },
  { group: 'Sound', name: 'A scale down the stairs', sound: true, world: `light 800 lux
block 25 x 111.7 x 5 mm aluminium fixed at -105 0 440 finish satin
block 25 x 115.0 x 5 mm aluminium fixed at -75 0 380 finish satin
block 25 x 121.8 x 5 mm aluminium fixed at -45 0 320 finish satin
block 25 x 129.1 x 5 mm aluminium fixed at -15 0 260 finish satin
block 25 x 136.8 x 5 mm aluminium fixed at 15 0 200 finish satin
block 25 x 140.8 x 5 mm aluminium fixed at 45 0 140 finish satin
block 25 x 149.2 x 5 mm aluminium fixed at 75 0 80 finish satin
block 25 x 158.1 x 5 mm aluminium fixed at 105 0 20 finish satin
ball 10 mm iron at -126.2 0 525 moving 0.166 0 0 spinning 5.284 y finish polished`,
    text: ['An iron ball bounces down eight aluminium bars and plays a scale. Every bar is 5 millimetres thick; only the length differs.', 'No sound was recorded. When the ball strikes, the bar bends by a few hundredths of a millimetre and swings back, one to two thousand times a second. How fast follows from its size, its stiffness and its weight. A bar half as long would sound two octaves higher.', 'The bars hang free, as if on threads. The number beside Sound is how loud it would be where you are looking from.'],
    acts: [['Again', e => { e.again(); }], ['Take the air away', e => { e.rewrite(t => `vacuum\n${t.replace(/vacuum.*\n/, '')}`); }], ['Bars of silver', e => { e.reset(); e.rewrite(t => t.replaceAll('aluminium', 'silver')); }], ['Give back the air and the aluminium', e => { e.reset(); }]] },
  { group: 'Sound', name: 'Same size, other pitch', sound: true, world: `light 800 lux
block 20 x 110 x 5 mm gold fixed at -70 0 50 finish polished
block 20 x 110 x 5 mm copper fixed at -35 0 50 finish polished
block 20 x 110 x 5 mm iron fixed at 0 0 50 finish polished
block 20 x 110 x 5 mm aluminium fixed at 35 0 50 finish satin
block 20 x 110 x 5 mm sapphire fixed at 70 0 50 finish polished`,
    text: ['Five bars of exactly the same size: gold, copper, iron, aluminium and sapphire. Click one to knock on it.', 'A stiff material swings back faster, a heavy one more slowly. Gold is heavy and soft, so it sounds lowest. Sapphire is light and five times as stiff as gold, so it sounds highest.', 'Iron and aluminium surprise most people: they sound nearly the same. Iron is almost three times as heavy, but also three times as stiff, and the two cancel.'],
    acts: [['One after the other', e => { e.tap([0, 1, 2, 3, 4]); }], ['Iron, then aluminium', e => { e.tap([2, 3, 2, 3]); }]] },
  { group: 'Sound', name: 'A glass that rings', sound: true, world: `light 700 lux
cup 70 x 90 x 1.5 mm glass fixed at 0 0 40`,
    text: ['A thin glass hangs in the air. Knock on its rim, then lower down.', 'The wall swings between two ovals, in and out, more than nine hundred times a second. It moves most at the rim. How long it sounds depends on what takes its energy: the air carries a little away as sound, and the glass itself turns some into heat.', 'Now stand it on the bench and knock again. The edge of its foot moves too, a tenth as far as the rim, and wherever it rubs against the stone the swinging is lost.'],
    acts: [['Stand it on the bench', e => { e.rewrite(t => t.replace('fixed at 0 0 40', 'at 0 0 0')); }], ['Hang it up again', e => { e.reset(); }], ['The same in silver', e => { e.rewrite(t => t.replace('glass', 'silver')); }]] },
  { group: 'Sound', name: 'The shape of a tone', laser: [0, 0, .6], world: `light 700 lux
cup 70 x 90 x 1.5 mm glass fixed at 0 0 40`,
    text: ['The same glass in the dark, dusted white and lit by a green laser. One of its tones is kept going, and every picture gathers the light of many swings.', 'What stands still stays bright. A place that swings sends its light now a little earlier, now a little later, and at certain distances it wipes itself out. From each dark ring to the next, a place swings some 130 millionths of a millimetre farther to each side.', 'Choose other tones, or click a place to see how far it goes.'],
    acts: [['Swing harder', e => { e.speed(1); e.shine(null, null, 1.5); }], ['Three waves around the rim', e => { e.speed(1); e.shine(0, 1, .6); }], ['Four waves', e => { e.speed(1); e.shine(0, 3, .4); }], ['Knock, and watch it fade in slow motion', e => { e.speed(.2); e.shine(0, -1); e.use('knock'); e.tap([0]); }]] },
  { group: 'Sound', name: 'What a plate does', laser: [0, 2, .5], tilt: .5, world: `light 700 lux
block 160 x 160 x 2 mm aluminium fixed at 0 0 40 finish satin`,
    text: ['A square sheet of aluminium. Every tone divides it into fields that swing against each other, and between them run lines that never move.', 'In 1787 Ernst Chladni showed this with sand. He strewed it on such plates and made them sound: it jumped away wherever they swung and stayed on the still lines. Here those lines are the brightest.', 'The higher the tone, the more fields. A knock wakes many tones at once, and the plate swings so far that all of it goes dark. After some ten seconds hardly more than one is left, and its rings open as it fades.'],
    acts: [['Its deepest tone', e => { e.shine(0, 0, .5); }], ['A ring', e => { e.shine(0, 2, .5); }], ['Five round fields', e => { e.shine(0, 13, .3); }], ['Higher still', e => { e.shine(0, 30, .3); }], ['Knock on it, and wait', e => { e.shine(0, -1); e.use('knock'); e.tap([0]); }]] },
  { group: 'Sound', name: 'What did you drop?', sound: true, world: `light 700 lux
tube 22 x 20 x 100 mm copper at 0 0 150 turn 10 y finish polished`,
    text: ['A copper pipe falls onto the bench. Now close your eyes, let someone else choose what falls next, and guess.', 'Every thing has its own tones, set by its shape and its material. Lying on the bench it soon falls silent: every place where it touches the stone rubs and turns the swinging into heat.', 'The first click is not a tone at all. The thing stops so suddenly that it pushes the air ahead of it.'],
    acts: [['Again', e => { e.again(); }], ...[['A silver coin', 'disc 26 x 2.3 mm silver at 0 0 120 turn 80 x finish polished'], ['An iron ring', 'tube 50 x 43 x 8 mm iron at 0 0 150 turn 65 x finish satin'], ['A tungsten rod', 'rod 8 x 90 mm tungsten at 0 0 120 turn 75 y finish polished'], ['A graphite block', 'block 60 x 30 x 10 mm graphite at 0 0 120 turn 20 y'], ['The pipe', 'tube 22 x 20 x 100 mm copper at 0 0 150 turn 10 y finish polished']].map(([name, one]) => [name, e => { e.rewrite(() => `light 700 lux\n${one}`); }])] },
  { group: 'Magnets', name: 'Where the field runs', world: `light 700 lux
disc 22 x 6 mm neodymium at -30 0 finish polished
block 34 x 12 x 6 mm neodymium at 14 6 turn 20 north right finish polished
ring 20 x 10 x 6 mm neodymium at 44 -16 finish polished
block 110 x 62 x 1 mm glass film fixed at 0 0 6.4`,
    text: ['A disc, a bar and a ring, all strong magnets. Just above them lies a sheet of glass with a green film on it, as one can buy it.', 'In the film float tiny flakes of nickel, and each turns until the field runs along it. Where the field runs flat through the film, the flakes lie flat and shine. Where it comes straight up, they stand on edge and the film stays dark. So the poles are dark, and a bright line shows where the field bends over from north to south.', 'Choose Move and push the glass about: the pattern stays with the magnets. The glass also keeps the three lying flat. Take it away, and they tip up and snap together.'],
    acts: [['How strong is it over the disc?', e => { e.probe(3, [-.03, 0, .0005]); }], ['Put iron next to the bar', e => { e.rewrite(t => `${t.replace(/\nnut.*/, '')}\nnut 13 x 6.8 x 6 mm iron at 20 -14`); }], ['Take the film away', e => { e.speed(.2); e.rewrite(t => t.replace(/\nblock 110.*/, '')); }], ['Put it back', e => { e.reset(); }]] },
  { group: 'Magnets', name: 'A magnet in a copper pipe', speed: 1, cut: .5, world: `light 800 lux
tube 24 x 16 x 110 mm copper stand fixed at -22 0 16 finish satin
tube 24 x 16 x 110 mm copper stand fixed at 22 0 16 finish satin
disc 14 x 10 mm neodymium at -22 0 128 finish polished
disc 14 x 10 mm titanium at 22 0 128 finish satin`,
    text: ['Two copper pipes, cut open. A magnet falls through the left one, a piece of titanium of the same size through the right one.', 'Copper is not magnetic. But where the magnet passes, the field in the wall changes, and a changing field drives a current round the pipe. That current makes a field of its own, which holds the magnet back. The faster it falls, the harder it is held, until that carries its whole weight. From then on it sinks at 2 centimetres a second.', 'All the energy of its fall goes into the copper as heat: about a hundredth of a joule.'],
    acts: [['Again', e => { e.again(); }], ['A thinner pipe', e => { e.rewrite(t => t.replace(/tube \d+/g, 'tube 18')); }], ['Pipes of titanium', e => { e.rewrite(t => t.replace(/mm copper( 500 C)?/g, 'mm titanium')); }], ['Copper at 500 °C', e => { e.rewrite(t => t.replace(/mm (copper|titanium)( 500 C)? stand/g, 'mm copper 500 C stand')); }], ['As it was', e => { e.reset(); }]] },
  { group: 'Magnets', name: 'Magnets that float', speed: .5, world: `light 700 lux
rod 7 x 150 mm titanium stand fixed at 0 0 finish satin
ring 20 x 7.6 x 2.5 mm neodymium at 0 0 finish polished
ring 20 x 7.6 x 2.5 mm neodymium at 0 0 66 north bottom finish polished
ring 20 x 7.6 x 2.5 mm neodymium at 0 0 134 finish polished`,
    text: ['Three magnets on a post. Each meets its neighbour with the same pole, and equal poles push each other away. So two of them float.', 'The push grows quickly as they come closer. Each ring sinks until the push carries it and all that floats above it. That is why the lower gap is the smaller one.', 'Without the post none of them would stay there for a moment. In 1842 Samuel Earnshaw showed that fixed magnets can never hold another one in the air by themselves: it always slips aside or flips over.'],
    acts: [['Again', e => { e.again(); }], ['Without the post', e => { e.speed(.1); e.rewrite(t => t.replace(/\nrod.*/, '')); }], ['Turn one over', e => { e.speed(.1); e.rewrite(t => t.replace(' north bottom', '')); }], ['As it was', e => { e.reset(); }]] },
  { group: 'Magnets', name: 'Six that find each other', speed: .08, world: `light 700 lux
ball 10 mm neodymium at -26 0 finish polished
ball 10 mm neodymium at 0 12 turn 70 x finish polished
ball 10 mm neodymium at 22 -6 turn 40 y finish polished
ball 10 mm neodymium at -8 -22 turn 120 x finish polished
ball 10 mm neodymium at 30 20 turn 90 y finish polished
ball 10 mm neodymium at -30 26 turn 200 x finish polished`,
    text: ['Six balls, each one a magnet with a north and a south pole. Nobody can see where their poles are.', 'Each turns the others and pulls them in, and the closer they are, the harder. After a tenth of a second they hang together as a chain, north to south. Time runs at a twelfth of its speed here; otherwise there would be nothing to see but the result.', 'Two of them in touch hold on to each other with more than four hundred times their weight.'],
    acts: [['Again', e => { e.again(); }], ['In real time', e => { e.speed(1); e.again(); }], ['Pull one away', e => { e.speed(1); e.use('move'); }]] },
  { group: 'Magnets', name: 'The ball that jumps', speed: 2, tilt: -.35, world: `light 200 lux
disc 24 x 10 mm neodymium fixed at 0 0 22 finish polished
disc 34 x 2 mm silica fixed at 0 0 20
ball 10 mm iron 850 C at 0 0 skin magnetite finish matte`,
    text: ['An iron ball at 850 °C lies under a strong magnet, with a glass plate between them. The magnet does nothing to it.', 'Every atom of iron is a small magnet. In cold iron they hold each other in line, and the ball can become a magnet as a whole. Above 770 °C heat shakes them out of line, and iron is no more magnetic than copper. Pierre Curie measured this in 1895.', 'Watch it cool. As it passes that point, it jumps.'],
    acts: [['Again', e => { e.again(); }], ['Look with a heat camera', e => { e.see('heat'); }], ['A ball of nickel at 400 °C', e => { e.see('light'); e.speed(6); e.rewrite(t => t.replace(/ball.*/, 'ball 10 mm nickel 400 C at 0 0 finish matte')); }], ['Iron again', e => { e.reset(); }]] },
  { group: 'Magnets', name: 'Too hot for a magnet', speed: 8, tilt: -.25, world: `light 500 lux
disc 24 x 10 mm neodymium fixed at 0 0 46 feed top 50 W finish polished
ball 12 mm iron at 0 0 33.9 finish polished
ball 12 mm iron at 0.4 0.2 21.8 finish polished
ball 12 mm iron at -0.3 0.3 9.7 finish polished
ring 66 x 60 x 14 mm silica fixed finish polished`,
    text: ['Three iron balls hang from a magnet and from each other: next to a magnet, iron becomes one too. The magnet is being heated from above.', 'The best magnets are the ones that heat ruins first. Above roughly 100 °C this one begins to lose strength for good: part after part of it turns over, and cooling does not bring it back. At 310 °C nothing is left.', 'Click the magnet to see how strong it still is.'],
    acts: [['How strong is it still?', e => { e.probe(0, [0, -.012, 0]); }], ['Again', e => { e.again(); }], ['Look with a heat camera', e => { e.see('heat'); }]] },
];
export const THINGS = [['Ball', 'ball 16 mm copper'], ['Cube', 'cube 14 mm iron'], ['Marble slab', 'block 36 x 36 x 6 mm marble'], ['Rod', 'rod 6 x 50 mm copper'], ['Tube', 'tube 14 x 10 x 30 mm aluminium'], ['Cup', 'cup 20 x 20 x 1.5 mm silver'], ['Coin', 'disc 24 x 2 mm gold'], ['Ice cube', 'cube 14 mm ice -18 C'], ['Cone', 'cone 16 x 20 mm titanium'], ['Ring', 'ring 20 x 14 x 5 mm gold'], ['Nut', 'nut 13 x 6.8 x 6.5 mm iron'], ['Magnet', 'disc 16 x 6 mm neodymium'], ['Prism', 'prism 16 x 30 mm glass'], ['Lens', 'lens 24 x 20 mm silica'], ['Clear plastic bar', 'block 60 x 10 x 12 mm polycarbonate'], ['Glass ball', 'ball 18 mm silica']];
